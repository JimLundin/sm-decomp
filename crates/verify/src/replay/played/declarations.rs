pub mod lock;
#[cfg(test)]
mod tests;

use std::path::Path;

use serde::{Deserialize, de::IgnoredAny};

use super::Outcome;

pub const PATH: &str = "scenarios/replay/movie-progress.toml";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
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
        for (index, admitted) in self.admitted.iter().enumerate() {
            admitted
                .validate()
                .map_err(|why| format!("{PATH}: {}: {why}", admitted.item))?;
            if self
                .admitted
                .iter()
                .take(index)
                .any(|earlier| earlier.kind == admitted.kind && earlier.item == admitted.item)
            {
                return Err(format!("{PATH}: {}: listed twice", admitted.item));
            }
        }
        Ok(self)
    }

    #[cfg(test)]
    pub(crate) fn unowned<'a>(&self, kind: Admits, items: &[&'a str]) -> Vec<&'a str> {
        items
            .iter()
            .copied()
            .filter(|item| {
                !self
                    .admitted
                    .iter()
                    .any(|admitted| admitted.kind == kind && admitted.item == *item)
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Admits {
    Borrowed,
    SeedHeld,
    Masked,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Admitted {
    pub(crate) kind: Admits,
    pub(crate) item: String,
    #[serde(default)]
    pub(crate) issues: Vec<u32>,
    #[serde(default)]
    pub(crate) tags: Vec<String>,
}

impl Admitted {
    fn validate(&self) -> Result<(), &'static str> {
        if self.item.is_empty() {
            return Err("an item has no text");
        }
        if !self.tags.iter().all(|tag| is_domain_tag(tag)) {
            return Err("a tag is not a domain tag such as E1");
        }
        match self.kind {
            Admits::Masked if self.issues.is_empty() && self.tags.is_empty() => {
                Err("a masked item names no issue and no domain tag")
            }
            Admits::Borrowed | Admits::SeedHeld if !self.tags.is_empty() => {
                Err("only a masked item may name a domain tag")
            }
            Admits::Borrowed | Admits::SeedHeld if self.issues.is_empty() => {
                Err("an item names no issue")
            }
            Admits::Borrowed | Admits::SeedHeld | Admits::Masked => Ok(()),
        }
    }
}

fn is_domain_tag(tag: &str) -> bool {
    let mut chars = tag.chars();
    chars.next().is_some_and(|first| first.is_ascii_uppercase())
        && !chars.as_str().is_empty()
        && chars.all(|digit| digit.is_ascii_digit())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listing {
    pub(crate) row: String,
    pub(crate) start: u64,
    pub(crate) end: u64,
    pub(crate) held: u64,
    pub(crate) outcome: Outcome,
    pub(crate) seed_frame: u64,
    pub(crate) frames: Option<[u64; 2]>,
    pub(crate) power_on: bool,
}

impl Listing {
    pub(crate) fn name(&self) -> String {
        format!("{}/{}-{}", self.row, self.start, self.end)
    }

    fn validate(&self) -> Result<(), &'static str> {
        let Some(asked) = self.end.checked_sub(self.start).filter(|asked| *asked > 0) else {
            return Err("the end must follow the seed cut");
        };
        let next = self
            .start
            .checked_add(self.held)
            .and_then(|last| last.checked_add(1))
            .filter(|cut| *cut <= self.end);
        match &self.outcome {
            Outcome::Pass if self.held == asked => Ok(()),
            Outcome::Difference { cut, field } if Some(*cut) == next && !field.is_empty() => Ok(()),
            Outcome::Unsupported { cut, dependency }
                if cut.is_some() && *cut == next && !dependency.is_empty() =>
            {
                Ok(())
            }
            Outcome::Pass | Outcome::Difference { .. } | Outcome::Unsupported { .. } => {
                Err("the outcome contradicts the held cuts or omits its field or dependency")
            }
            Outcome::DataFailure { .. } | Outcome::CheckpointFailure { .. } => Err(
                "the outcome must describe a completed run, a difference or an unsupported dependency",
            ),
        }
    }
}
