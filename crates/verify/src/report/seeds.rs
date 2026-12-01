use std::collections::{BTreeMap, btree_map::Entry};
use std::path::Path;

use crate::lock::{Lock, Row, Start};
use oracle_record::room_seeds::MovieSeeds;

fn table_path(movie: &str) -> String {
    format!("movies/room-seeds-{movie}.toml")
}

pub struct Seeds<'a> {
    root: &'a Path,
    tables: BTreeMap<String, MovieSeeds>,
}

impl<'a> Seeds<'a> {
    pub const fn new(root: &'a Path) -> Self {
        Self {
            root,
            tables: BTreeMap::new(),
        }
    }

    pub fn frame(&mut self, capture: &str, wanted: u32) -> Result<u64, String> {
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

    pub fn first_frame(&mut self, row: &Row) -> Result<u64, String> {
        match &row.start {
            Start::PowerOn => Ok(0),
            Start::Seed { capture, index } => self.frame(capture, *index),
        }
    }

    pub fn following<'l>(&mut self, lock: &'l Lock, row: &Row) -> Result<Option<&'l Row>, String> {
        let played = row_movie(row);
        let next = self.first_frame(row)?.saturating_add(row.frames.0);
        let mut found: Option<&'l Row> = None;
        for candidate in &lock.rows {
            let Start::Seed {
                capture: own,
                index,
            } = &candidate.start
            else {
                continue;
            };
            if movie(own) != played || self.find_frame(own, *index)? != Some(next) {
                continue;
            }
            if let Some(first) = found.replace(candidate) {
                return Err(format!(
                    "two rows follow {}: {} and {}",
                    row.id, first.id, candidate.id
                ));
            }
        }
        Ok(found)
    }
}

pub(super) fn movie(capture: &str) -> Option<&str> {
    capture.split('-').next()
}

pub fn row_movie(row: &Row) -> Option<&str> {
    match &row.start {
        Start::PowerOn => row.id.0.split('-').next(),
        Start::Seed { capture, .. } => movie(capture),
    }
}
