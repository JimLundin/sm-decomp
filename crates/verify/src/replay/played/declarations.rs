pub(crate) mod lock;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde::{Deserialize, de::IgnoredAny};

use super::Outcome;

pub(crate) const PATH: &str = "scenarios/replay/movie-progress.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listed {
    pub(crate) movie: String,
    pub(crate) run: Vec<Listing>,
    #[serde(default)]
    pub(crate) admitted: Vec<Admitted>,
    #[serde(rename = "stretch")]
    _stretches: Option<IgnoredAny>,
}

impl Listed {
    pub(crate) fn read(root: &Path) -> Result<Self, String> {
        let path = root.join(PATH);
        let text =
            std::fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
        Self::parse(&text)
    }

    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let listed: Self = toml::from_str(text).map_err(|err| format!("{PATH}: {err}"))?;
        listed.validated()
    }

    pub(crate) fn validated(self) -> Result<Self, String> {
        for run in &self.run {
            run.validate()
                .map_err(|why| format!("{PATH}: {}: {why}", run.name()))?;
        }
        for (at, admitted) in self.admitted.iter().enumerate() {
            self.validate_admission(at, admitted)?;
        }
        Ok(self)
    }

    fn validate_admission(&self, at: usize, admitted: &Admitted) -> Result<(), String> {
        admitted
            .validate()
            .map_err(|why| admission_error(admitted, why))?;
        if self.has_earlier(at, admitted) {
            Err(admission_error(admitted, Invalid::ListedTwice))
        } else {
            Ok(())
        }
    }

    fn has_earlier(&self, at: usize, admitted: &Admitted) -> bool {
        self.admitted
            .iter()
            .take(at)
            .any(|earlier| earlier.kind == admitted.kind && earlier.item == admitted.item)
    }

    #[cfg(test)]
    pub(super) fn test_run(run: Listing, admitted: Vec<Admitted>) -> Self {
        Self {
            movie: "any".to_owned(),
            run: Vec::from([run]),
            admitted,
            _stretches: None,
        }
        .validated()
        .unwrap()
    }

    #[cfg(test)]
    pub(crate) fn unowned(&self, kind: Admits, items: &[&str]) -> Vec<String> {
        items
            .iter()
            .copied()
            .filter(|&item| !self.is_admitted(kind, item))
            .map(str::to_owned)
            .collect()
    }

    #[cfg(test)]
    fn is_admitted(&self, kind: Admits, item: &str) -> bool {
        self.admitted
            .iter()
            .any(|admitted| admitted.kind == kind && admitted.item == item)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Invalid {
    ListedTwice,
    EmptyItem,
    NotDomainTag,
    MaskedUnowned,
    TagOutsideMask,
    NoIssue,
    EndBeforeSeed,
    Contradicts,
    Unfinished,
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::ListedTwice => "listed twice",
            Self::EmptyItem => "an item has no text",
            Self::NotDomainTag => "a tag is not a domain tag such as E1",
            Self::MaskedUnowned => "a masked item names no issue and no domain tag",
            Self::TagOutsideMask => "only a masked item may name a domain tag",
            Self::NoIssue => "an item names no issue",
            Self::EndBeforeSeed => "the end must follow the seed cut",
            Self::Contradicts => {
                "the outcome contradicts the held cuts or omits its field or dependency"
            }
            Self::Unfinished => {
                "the outcome must describe a completed run, a difference or an unsupported dependency"
            }
        })
    }
}

fn admission_error(admitted: &Admitted, why: Invalid) -> String {
    format!("{PATH}: {}: {why}", admitted.item)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Admits {
    Borrowed,
    SeedHeld,
    Masked,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Admitted {
    pub(crate) kind: Admits,
    pub(crate) item: String,
    #[serde(default)]
    pub(crate) issues: Vec<u32>,
    #[serde(default)]
    pub(crate) tags: Vec<String>,
}

impl Admitted {
    fn validate(&self) -> Result<(), Invalid> {
        if self.item.is_empty() {
            Err(Invalid::EmptyItem)
        } else {
            Ok(())
        }?;
        if self.tags.iter().all(|tag| is_domain_tag(tag)) {
            Ok(())
        } else {
            Err(Invalid::NotDomainTag)
        }?;
        match (self.kind, self.issues.as_slice(), self.tags.as_slice()) {
            (Admits::Masked, [], []) => Err(Invalid::MaskedUnowned),
            (Admits::Borrowed | Admits::SeedHeld, _, [_, ..]) => Err(Invalid::TagOutsideMask),
            (Admits::Borrowed | Admits::SeedHeld, [], []) => Err(Invalid::NoIssue),
            (Admits::Masked, [_, ..], _)
            | (Admits::Masked, [], [_, ..])
            | (Admits::Borrowed | Admits::SeedHeld, [_, ..], []) => Ok(()),
        }
    }
}

fn is_domain_tag(tag: &str) -> bool {
    let mut chars = tag.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_uppercase())
        && !chars.as_str().is_empty()
        && chars.all(|digit| digit.is_ascii_digit())
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Origin {
    PowerOn,
    Seeded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listing {
    pub(crate) row: String,
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) held: u64,
    pub(crate) outcome: Outcome,
    pub(crate) seed_frame: u64,
    pub(crate) frames: Option<[u64; 2]>,
    pub(crate) origin: Origin,
}

impl Listing {
    pub(crate) fn name(&self) -> String {
        format!("{}/{}-{}", self.row, self.start, self.end)
    }

    fn validate(&self) -> Result<(), Invalid> {
        let Some(asked) = self.end.checked_sub(self.start).filter(|&asked| asked > 0) else {
            return Err(Invalid::EndBeforeSeed);
        };
        let next = self
            .start
            .checked_add(self.held)
            .and_then(|last| last.checked_add(1))
            .filter(|&cut| cut <= self.end);
        check_outcome(&self.outcome, self.held, asked, next)
    }
}

fn check_outcome(
    outcome: &Outcome,
    held: u64,
    asked: u64,
    next: Option<u64>,
) -> Result<(), Invalid> {
    match outcome {
        Outcome::Pass => {
            if held == asked {
                Ok(())
            } else {
                Err(Invalid::Contradicts)
            }
        }
        Outcome::Difference { cut, field } => {
            if next.as_ref() == Some(cut) && !field.is_empty() {
                Ok(())
            } else {
                Err(Invalid::Contradicts)
            }
        }
        Outcome::Unsupported { cut, dependency } => {
            if cut.is_some() && cut == &next && !dependency.is_empty() {
                Ok(())
            } else {
                Err(Invalid::Contradicts)
            }
        }
        Outcome::DataFailure { .. } | Outcome::CheckpointFailure { .. } => Err(Invalid::Unfinished),
    }
}
