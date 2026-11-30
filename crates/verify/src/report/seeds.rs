use std::collections::BTreeMap;
use std::path::Path;

use crate::lock::{Lock, Row, Start};
use oracle_record::room_seeds::RoomSeeds;

fn table_path(capture: &str) -> String {
    format!("movies/room-seeds-{capture}.toml")
}

pub struct Seeds<'a> {
    root: &'a Path,
    frames: BTreeMap<String, BTreeMap<u32, u64>>,
}

impl<'a> Seeds<'a> {
    pub const fn new(root: &'a Path) -> Self {
        Self {
            root,
            frames: BTreeMap::new(),
        }
    }

    fn of(&mut self, capture: &str) -> Result<&BTreeMap<u32, u64>, String> {
        if !self.frames.contains_key(capture) {
            let table = RoomSeeds::read(&self.root.join(table_path(capture)))?;
            let frames = table
                .seed
                .iter()
                .map(|seed| (seed.room_index, seed.movie_frame))
                .collect();
            self.frames.insert(capture.to_owned(), frames);
        }
        self.frames
            .get(capture)
            .ok_or_else(|| format!("{}: not read", table_path(capture)))
    }

    pub fn frame(&mut self, capture: &str, wanted: u32) -> Result<u64, String> {
        self.of(capture)?
            .get(&wanted)
            .copied()
            .ok_or_else(|| format!("{}: missing seed {wanted}", table_path(capture)))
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
            if movie(own) != played || self.of(own)?.get(index) != Some(&next) {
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
