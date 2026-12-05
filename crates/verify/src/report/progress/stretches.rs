use std::fmt::{self, Display, Write as _};

use serde::{Deserialize, de::IgnoredAny};

use super::{MOVIE, cell_frames, power_on_bar};
pub(super) use crate::replay::played::declarations::PATH as STRETCHES;

const ISSUES: &str = "https://github.com/JimLundin/sm-decomp/issues";

const CELLS: u64 = 20;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listed {
    movie: String,
    #[serde(rename = "run")]
    _runs: Option<IgnoredAny>,
    #[serde(rename = "admitted")]
    _admitted: Option<IgnoredAny>,
    stretch: Vec<Stretch>,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Stretch {
    name: String,
    frames: [u64; 2],
    issue: Issue,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
struct Issue(u32);

impl Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[#{}]({ISSUES}/{})", self.0, self.0)
    }
}

impl Stretch {
    const fn len(&self) -> u64 {
        let [first, last] = self.frames;
        last.saturating_sub(first).saturating_add(1)
    }

    fn started(&self, started: u64) -> u64 {
        let [first, last] = self.frames;
        started.min(last).saturating_add(1).saturating_sub(first)
    }
}

pub(super) fn stretches(text: &str, movie: &str, total: u64) -> Result<Vec<Stretch>, String> {
    let listed: Listed = toml::from_str(text).map_err(|e| format!("{STRETCHES}: {e}"))?;
    if listed.movie != movie {
        return Err(format!(
            "{STRETCHES}: the stretches divide {}, not the milestone's {movie}",
            listed.movie
        ));
    }
    let mut next = 1_u64;
    for stretch in &listed.stretch {
        let [first, last] = stretch.frames;
        if first != next || last < first {
            return Err(format!(
                "{STRETCHES}: {} has frames {first} to {last}, not from {next}, the frame after \
                 the stretch before",
                stretch.name
            ));
        }
        next = last.saturating_add(1);
    }
    if next != total.saturating_add(1) {
        return Err(format!(
            "{STRETCHES}: the stretches end at frame {}, not the milestone's {total}",
            next.saturating_sub(1)
        ));
    }
    Ok(listed.stretch)
}

impl Stretch {
    fn place(&self, total: u64) -> String {
        let [first, last] = self.frames;
        (0..MOVIE)
            .map(|cell| {
                let (from, to) = cell_frames(cell, total);
                if from <= to && from <= last && first <= to {
                    '━'
                } else {
                    '·'
                }
            })
            .collect()
    }
}

pub(super) fn table(stretches: &[Stretch], started: u64) -> String {
    let total = stretches.last().map_or(0, |stretch| stretch.frames[1]);
    let mut out = String::from(
        "| Stretch | In the movie | From power-on | Work |\n\
         | --- | --- | --- | --- |\n",
    );
    let mut bolded = false;
    for stretch in stretches {
        let from_power_on = stretch.started(started);
        let frames = stretch.len();
        let complete = from_power_on == frames;
        let name = if complete || bolded {
            stretch.name.clone()
        } else {
            bolded = true;
            format!("**{}**", stretch.name)
        };
        let mark = if complete { "&nbsp;✓" } else { "" };
        let _ = writeln!(
            out,
            "| {name} | `{}` | `{}`{mark} | {} |",
            stretch.place(total),
            power_on_bar(from_power_on, frames, CELLS),
            stretch.issue
        );
    }
    out
}

#[cfg(test)]
mod tests;
