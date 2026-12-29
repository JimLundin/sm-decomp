use std::path::Path;

use super::{Listed, Listing, Origin, PATH};
use crate::lock::{Lock, Row, RowId, Start};
use crate::replay::seeds::{Seeds, row_movie};

const LOCK: &str = "scenarios/locks/lsnes.toml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) seed: u64,
    pub(crate) held: u64,
    pub(crate) origin: Origin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeldFrames {
    pub(crate) first: u64,
    pub(crate) last: u64,
}

impl From<HeldFrames> for [u64; 2] {
    fn from(held: HeldFrames) -> Self {
        [held.first, held.last]
    }
}

impl Run {
    pub(crate) fn frames(&self) -> Option<HeldFrames> {
        if self.held == 0 {
            None
        } else {
            Some(HeldFrames {
                first: self.seed.saturating_add(1),
                last: self.seed.saturating_add(self.held),
            })
        }
    }
}

pub(crate) fn runs(root: &Path, seeds: &mut Seeds, movie: &str) -> Result<Vec<Run>, String> {
    let runs = Listed::read(root)?;
    listed(&lock(root)?, seeds, &runs, movie)
}

fn lock(root: &Path) -> Result<Lock, String> {
    let path = root.join(LOCK);
    let text =
        std::fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
    Lock::parse(&text).map_err(|err| format!("{LOCK}: {err}"))
}

fn listed(
    lock: &Lock,
    seeds: &mut Seeds,
    listed: &Listed,
    movie: &str,
) -> Result<Vec<Run>, String> {
    if listed.movie == movie {
        listed
            .run
            .iter()
            .map(|listing| checked(lock, seeds, movie, listing))
            .collect()
    } else {
        Err(format!(
            "{PATH}: the runs play {}, not the milestone's {movie}",
            listed.movie
        ))
    }
}

fn reach(lock: &Lock, seeds: &mut Seeds, row: &Row, wanted: u64) -> Result<u64, String> {
    let mut cuts = row.frames.count();
    let mut last = row;
    while cuts <= wanted
        && let Some(next) = seeds
            .following(lock, last)?
            .and_then(|index| lock.rows.get(index))
    {
        cuts = cuts.saturating_add(next.frames.count());
        last = next;
    }
    Ok(cuts)
}

fn wrong(listing: &Listing, what: &str) -> String {
    format!("{PATH}: {} from cut {}: {what}", listing.row, listing.start)
}

fn checked(lock: &Lock, seeds: &mut Seeds, movie: &str, listing: &Listing) -> Result<Run, String> {
    let row = lock
        .row(&RowId(listing.row.clone()))
        .ok_or_else(|| wrong(listing, &format!("no such row in {LOCK}")))?;
    if row_movie(row) == Some(movie) {
        Ok(())
    } else {
        Err(wrong(listing, &format!("not a row of the {movie} movie")))
    }?;
    let first = seeds.first_frame(row)?;
    let cuts = reach(lock, seeds, row, listing.end)?;
    if listing.end >= cuts {
        Err(wrong(
            listing,
            &format!(
                "asks for cuts {} to {}, outside the {cuts} it can play back to back",
                listing.start, listing.end
            ),
        ))
    } else {
        Ok(())
    }?;
    confirmed(
        Run {
            seed: first.saturating_add(listing.start),
            held: listing.held,
            origin: if row.start == Start::PowerOn && listing.start == 0 {
                Origin::PowerOn
            } else {
                Origin::Seeded
            },
        },
        listing,
    )
}

fn confirmed(run: Run, listing: &Listing) -> Result<Run, String> {
    if listing.seed_frame == run.seed {
        Ok(())
    } else {
        Err(wrong(
            listing,
            &format!("seeds at movie frame {}", run.seed),
        ))
    }?;
    if listing.frames == run.frames().map(<[u64; 2]>::from) {
        Ok(())
    } else {
        Err(wrong(
            listing,
            &format!(
                "holds movie frames {}",
                crate::replay::failure_text(&run.frames())
            ),
        ))
    }?;
    if listing.origin == run.origin {
        Ok(run)
    } else {
        Err(wrong(listing, &format!("origin is {:?}", run.origin)))
    }
}

#[cfg(test)]
mod tests;
