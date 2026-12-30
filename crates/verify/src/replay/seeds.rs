use std::collections::{BTreeMap, btree_map::Entry};
use std::path::Path;

use crate::lock::{Lock, Row, Start};
use oracle_record::room_seeds::MovieSeeds;

fn table_path(movie: &str) -> String {
    format!("movies/room-seeds-{movie}.toml")
}

pub(crate) struct Seeds<'root> {
    root: &'root Path,
    tables: BTreeMap<String, MovieSeeds>,
}

impl Seeds<'_> {
    pub(crate) const fn new(root: &Path) -> Seeds<'_> {
        Seeds {
            root,
            tables: BTreeMap::new(),
        }
    }

    pub(crate) fn frame(&mut self, capture: &str, wanted: u32) -> Result<u64, String> {
        self.find_frame(capture, wanted)?
            .ok_or_else(|| format!("capture {capture}: missing seed {wanted}"))
    }

    fn find_frame(&mut self, capture: &str, index: u32) -> Result<Option<u64>, String> {
        let name = movie(capture).ok_or_else(|| format!("missing movie for {capture}"))?;
        let table = match self.tables.entry(name.to_owned()) {
            Entry::Occupied(table) => table.into_mut(),
            Entry::Vacant(slot) => {
                slot.insert(MovieSeeds::read(&self.root.join(table_path(name)))?)
            }
        };
        let seeds = table
            .capture(capture)
            .ok_or_else(|| format!("{}: missing capture {capture}", table_path(name)))?;
        Ok(seeds
            .iter()
            .find(|seed| seed.room_index == index)
            .map(|seed| seed.movie_frame))
    }

    pub(crate) fn first_frame(&mut self, row: &Row) -> Result<u64, String> {
        match &row.start {
            Start::PowerOn => Ok(0),
            Start::Seed { capture, index } => self.frame(capture, *index),
        }
    }

    fn candidate_frame(
        &mut self,
        start: &Start,
        played: Option<&str>,
    ) -> Result<Option<u64>, String> {
        let Start::Seed { capture, index } = start else {
            return Ok(None);
        };
        if movie(capture) == played {
            self.find_frame(capture, *index)
        } else {
            Ok(None)
        }
    }

    pub(super) fn following(&mut self, lock: &Lock, row: &Row) -> Result<Option<usize>, String> {
        let played = row_movie(row);
        let next = self.first_frame(row)?.saturating_add(row.frames.count());
        let mut following = lock
            .rows
            .iter()
            .enumerate()
            .filter_map(|(ordinal, candidate)| {
                match self.candidate_frame(&candidate.start, played) {
                    Ok(start) => start
                        .filter(|&frame| frame == next)
                        .map(|_| Ok((ordinal, candidate))),
                    Err(fault) => Some(Err(fault)),
                }
            });
        match following.next().transpose()? {
            Some((ordinal, first)) => match following.next().transpose()? {
                Some((_, second)) => Err(format!(
                    "two rows follow {}: {} and {}",
                    row.id, first.id, second.id
                )),
                None => Ok(Some(ordinal)),
            },
            None => Ok(None),
        }
    }
}

fn movie(capture: &str) -> Option<&str> {
    capture.split('-').next()
}

pub(crate) fn row_movie(row: &Row) -> Option<&str> {
    match &row.start {
        Start::PowerOn => row.id.as_str().split('-').next(),
        Start::Seed { capture, .. } => movie(capture),
    }
}
