pub(super) mod milestone;
mod stretches;

use std::fmt::Write as _;
use std::path::Path;

use self::milestone::Milestone;
use super::seeds::{Seeds, row_movie};
use super::{COMMAND, read};
use crate::lock::{Lock, Row, RowId, Start};
use crate::replay::played::declarations::{Listed, Listing, PATH as PLAYED};

pub(super) const PATH: &str = "README.md";
const LOCK: &str = "scenarios/locks/lsnes.toml";

const THESIS: &str = "**The goal** is to model Super Metroid's behaviour, all of it, as named behaviours, so \
each one can be reproduced exactly, adjusted (the space jump timing), added (respin) or removed \
(lag). In the end only this engine runs. The emulator, running the original, unmodified ROM, is \
the oracle that proves the vanilla behaviours exact: every compared frame cut and output byte \
matches.";

#[derive(Clone, Debug, PartialEq, Eq)]
struct Run {
    seed: u64,
    held: u64,
    power_on: bool,
}

impl Run {
    fn frames(&self) -> Option<(u64, u64)> {
        (self.held > 0).then(|| {
            (
                self.seed.saturating_add(1),
                self.seed.saturating_add(self.held),
            )
        })
    }
}

fn runs(root: &Path, seeds: &mut Seeds, movie: &str) -> Result<Vec<Run>, String> {
    let runs = Listed::read(root)?;
    listed(&lock(root)?, seeds, &runs, movie)
}

fn lock(root: &Path) -> Result<Lock, String> {
    Lock::parse(&read(&root.join(LOCK))?).map_err(|e| format!("{LOCK}: {e}"))
}

fn listed(
    lock: &Lock,
    seeds: &mut Seeds,
    listed: &Listed,
    movie: &str,
) -> Result<Vec<Run>, String> {
    if listed.movie != movie {
        return Err(format!(
            "{PLAYED}: the runs play {}, not the milestone's {movie}",
            listed.movie
        ));
    }
    listed
        .run
        .iter()
        .map(|listing| checked(lock, seeds, movie, listing))
        .collect()
}

fn reach(lock: &Lock, seeds: &mut Seeds, row: &Row, wanted: u64) -> Result<u64, String> {
    let mut cuts = row.frames.0;
    let mut last = row;
    while cuts <= wanted
        && let Some(next) = seeds.following(lock, last)?
    {
        cuts = cuts.saturating_add(next.frames.0);
        last = next;
    }
    Ok(cuts)
}

fn checked(lock: &Lock, seeds: &mut Seeds, movie: &str, listing: &Listing) -> Result<Run, String> {
    let wrong = |what: String| {
        format!(
            "{PLAYED}: {} from cut {}: {what}",
            listing.row, listing.start
        )
    };
    let row = lock
        .row(&RowId(listing.row.clone()))
        .ok_or_else(|| wrong(format!("no such row in {LOCK}")))?;
    if row_movie(row) != Some(movie) {
        return Err(wrong(format!("not a row of the {movie} movie")));
    }
    let first = seeds.first_frame(row)?;
    let cuts = reach(lock, seeds, row, listing.end)?;
    if listing.end >= cuts {
        return Err(wrong(format!(
            "asks for cuts {} to {}, outside the {cuts} it can play back to back",
            listing.start, listing.end
        )));
    }
    let run = Run {
        seed: first.saturating_add(listing.start),
        held: listing.held,
        power_on: row.start == Start::PowerOn && listing.start == 0,
    };
    if listing.seed_frame != run.seed {
        return Err(wrong(format!("seeds at movie frame {}", run.seed)));
    }
    if listing.frames != run.frames().map(<[u64; 2]>::from) {
        return Err(wrong(format!("holds movie frames {:?}", run.frames())));
    }
    if listing.power_on != run.power_on {
        return Err(wrong(format!("power_on is {}", run.power_on)));
    }
    Ok(run)
}

fn passing(runs: &[Run], after: u64, through: u64) -> u64 {
    let mut spans: Vec<(u64, u64)> = runs
        .iter()
        .filter_map(Run::frames)
        .map(|(from, to)| (from.max(after.saturating_add(1)), to.min(through)))
        .filter(|(from, to)| from <= to)
        .collect();
    spans.sort_unstable();
    let mut counted = 0_u64;
    let mut uncounted = after.saturating_add(1);
    for (from, to) in spans {
        let from = from.max(uncounted);
        if from <= to {
            counted = counted.saturating_add(to.saturating_sub(from).saturating_add(1));
            uncounted = to.saturating_add(1);
        }
    }
    counted
}

fn from_start(runs: &[Run], total: u64) -> u64 {
    runs.iter()
        .filter(|run| run.power_on)
        .map(|run| run.held.min(total))
        .max()
        .unwrap_or_default()
}

fn percent(count: u64, total: u64) -> String {
    let tenths = count
        .min(total)
        .saturating_mul(1000)
        .checked_div(total)
        .unwrap_or(0);
    let tenths = if count == 0 || total == 0 {
        0
    } else if count >= total {
        1000
    } else {
        tenths.clamp(1, 999)
    };
    format!("{}.{}%", tenths / 10, tenths % 10)
}

fn filled(count: u64, total: u64, cells: u64) -> u64 {
    if count == 0 {
        0
    } else {
        count
            .min(total)
            .saturating_mul(cells)
            .checked_div(total)
            .map_or(0, |filled| filled.max(1))
    }
}

fn power_on_bar(started: u64, total: u64, cells: u64) -> String {
    let started = filled(started, total, cells);
    (0..cells)
        .map(|cell| if cell < started { '█' } else { '░' })
        .collect()
}

const MOVIE: u64 = 40;

fn cell_frames(cell: u64, total: u64) -> (u64, u64) {
    let edge = |cell: u64| cell.saturating_mul(total) / MOVIE;
    (edge(cell).saturating_add(1), edge(cell.saturating_add(1)))
}

fn headline(runs: &[Run], total: u64, started: u64) -> String {
    let counted: Vec<(u64, u64, u64)> = (0..MOVIE)
        .map(|cell| {
            let (first, last) = cell_frames(cell, total);
            let frames = last.saturating_add(1).saturating_sub(first);
            let held = passing(runs, first.saturating_sub(1), last);
            let from_start = started.min(last).saturating_add(1).saturating_sub(first);
            (frames, held, from_start)
        })
        .collect();
    let mut cells: Vec<char> = counted
        .iter()
        .map(|&(frames, held, from_start)| {
            if held <= frames.saturating_sub(held) {
                '░'
            } else if from_start > held.saturating_sub(from_start) {
                '█'
            } else {
                '▓'
            }
        })
        .collect();
    let whole = passing(runs, 0, total) >= total;
    if !whole && !cells.contains(&'░') {
        let unheld = |&(frames, held, _): &(u64, u64, u64)| frames.saturating_sub(held);
        let most = counted.iter().map(unheld).max().unwrap_or_default();
        if let Some(cell) = counted
            .iter()
            .position(|counts| unheld(counts) == most)
            .and_then(|cell| cells.get_mut(cell))
        {
            *cell = '░';
        }
    }
    cells.into_iter().collect()
}

pub(super) fn page(root: &Path) -> Result<String, String> {
    let milestone = Milestone::read(root)?;
    let mut seeds = Seeds::new(root);
    let (capture, index) = milestone.end()?;
    let total = seeds.frame(capture, index)?;
    let runs = runs(root, &mut seeds, &milestone.movie)?;
    let stretches = stretches::stretches(
        &read(&root.join(stretches::STRETCHES))?,
        &milestone.movie,
        total,
    )?;
    let mut out = format!(
        "# sm-decomp\n\n{THESIS}\n\n<!-- Generated by `{COMMAND}` from {PLAYED}, {}, the lock \
         and the plan (`verify::report::readme`); never edit it by hand. -->\n\n## Progress\n\n",
        stretches::STRETCHES
    );
    let _ = writeln!(
        out,
        "The milestone is **{}** in the {}% movie. A frame passes when the engine, playing alone \
         from a recorded seed on the movie's pads, matches every compared field at its cut.\n",
        milestone.name, milestone.movie,
    );
    let started = from_start(&runs, total);
    let _ = writeln!(
        out,
        "```text\n{}  {} · {}\n```\n\n`█` held continuously from power-on \
         · `▓` passes from a later seed · `░` doesn't pass yet\n",
        headline(&runs, total, started),
        percent(started, total),
        percent(passing(&runs, 0, total), total),
    );
    out.push_str(
        "### By stretch\n\nA ✓ marks a stretch completed in a single run from power-on. The first \
         stretch still in progress from power-on is in bold.\n\n",
    );
    out.push_str(&stretches::table(&stretches, started));
    out.push_str(
        "
## Lines by language

![Line counts and share of repository lines by language and file format][lines]

CI counts tracked text on `main`, including tests, documentation and configuration.
Each share uses physical lines.

[Browse the code map][map] · [Download the per-file CSV][csv]

[lines]: https://raw.githubusercontent.com/JimLundin/sm-decomp/codebase-report/languages.svg
[map]: https://github.com/JimLundin/sm-decomp/tree/codebase-report
[csv]: https://raw.githubusercontent.com/JimLundin/sm-decomp/codebase-report/files.csv
",
    );
    out.push_str("\nBuilding and checking it are in [BUILDING](docs/BUILDING.md).\n");
    Ok(out)
}

#[cfg(test)]
mod tests;
