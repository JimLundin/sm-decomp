//! The milestone's movie in the stretches being worked, from [`STRETCHES`]: each drawn where it
//! lies in the whole movie, with a bar of its frames held from power-on, a tick when those frames
//! cover the whole stretch.

use std::fmt::{self, Display, Write as _};

use serde::Deserialize;

use super::{MOVIE, cell_frames, power_on_bar};

/// The stretches, from the repository root.
pub(super) const STRETCHES: &str = "scenarios/replay/stretches.toml";

/// Where the README links a work issue.
const ISSUES: &str = "https://github.com/JimLundin/sm-decomp/issues";

/// The cells of a stretch's power-on bar, half the movie's, so the table stays narrow.
const CELLS: u64 = 20;

/// The stretches file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listed {
    /// The movie they divide, the milestone's.
    movie: String,
    stretch: Vec<Stretch>,
}

/// A piece of the movie being worked.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Stretch {
    /// What the player sees.
    name: String,
    /// The first and last movie frame.
    frames: [u64; 2],
    /// The work issue that plays it.
    issue: Issue,
}

/// A work issue's number.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
struct Issue(u32);

impl Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[#{}]({ISSUES}/{})", self.0, self.0)
    }
}

impl Stretch {
    /// How many frames it has.
    const fn len(&self) -> u64 {
        let [first, last] = self.frames;
        last.saturating_sub(first).saturating_add(1)
    }

    /// The frames of it among the first `started` held continuously from power-on.
    fn started(&self, started: u64) -> u64 {
        let [first, last] = self.frames;
        started.min(last).saturating_add(1).saturating_sub(first)
    }
}

/// The stretches `text` divides `movie` into, when they cover its frames 1 to `total` back to
/// back.
///
/// # Errors
///
/// Why the file can't be read as stretches of `movie`, or the first frame a stretch leaves
/// uncovered or covers twice.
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
    /// Where it lies in the movie of `total` frames: the cells of [`MOVIE`] that draw any of its
    /// frames, `━`, among the others, `·`.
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

/// The table of `stretches` plotted in the movie, whose first `started` frames pass from power-on.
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
