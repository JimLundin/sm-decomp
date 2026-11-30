//! Sprite maps and frame lists shared by the scene and projectile importers.

use crate::reader::{Place, Reader, Refused, Why};
use data::assets::samus::{SpriteId, SpriteSheet};
use data::spritemap::Spritemap;
use std::num::NonZeroU16;

/// Allocates sprite IDs in first-use order and reuses the ID of an existing map.
pub struct SheetBuilder<'a> {
    read: Reader<'a>,
    places: Vec<Place>,
    sheet: SpriteSheet,
}

impl<'a> SheetBuilder<'a> {
    #[must_use]
    pub fn new(read: Reader<'a>) -> Self {
        Self {
            read,
            places: Vec::new(),
            sheet: SpriteSheet::default(),
        }
    }

    /// # Errors
    /// Refuses unreadable maps and sheets that exhaust the sprite ID range.
    pub fn picture(&mut self, at: Place, record: &str) -> Result<SpriteId, Refused> {
        let read = self.read.record(record);
        let index = self
            .places
            .iter()
            .position(|&place| place == at)
            .unwrap_or(self.places.len());
        let id = SpriteId(u16::try_from(index).map_err(|_| read.refused(Why::Range))?);
        if index == self.places.len() {
            self.sheet.sprites.push(read.spritemap(at)?);
            self.places.push(at);
        }
        Ok(id)
    }

    /// Look up a map already placed in the sheet.
    #[must_use]
    pub fn get(&self, id: SpriteId) -> Option<&Spritemap> {
        self.sheet.sprites.get(usize::from(id.0))
    }

    /// The sheet and its verification-only source places in matching order.
    #[must_use]
    pub fn finish(self) -> (SpriteSheet, Vec<Place>) {
        (self.sheet, self.places)
    }

    /// Read an ordinary scene drawing, which needs at least one visible piece.
    ///
    /// # Errors
    /// Refuses unreadable maps and maps outside the scene's sprite count range.
    pub fn drawing(&mut self, at: Place, record: &str) -> Result<SpriteId, Refused> {
        let id = self.picture(at, record)?;
        self.get(id)
            .filter(|map| (1..=128).contains(&map.entries.len()))
            .map(|_| id)
            .ok_or_else(|| Refused::new(record, Why::Range))
    }
}

/// The hold and picture pointer common to the original frame records.
pub struct Frame {
    /// Time for which this frame is shown.
    pub hold: u16,
    /// Address of the picture in the supplied art bank.
    pub picture: Place,
}

/// List controls occupy the same word as a picture's hold.
pub enum Entry {
    Frame(Frame),
    Control(u16),
}

/// A cursor over fixed-width records that start with a hold and a picture.
pub struct FrameList<'a> {
    read: Reader<'a>,
    at: Place,
    stride: usize,
    art_bank: u8,
}

impl Frame {
    /// # Errors
    /// Refuses zero, which projectile lists allow, and words above the duration range.
    pub fn duration(&self, read: Reader<'_>) -> Result<NonZeroU16, Refused> {
        NonZeroU16::new(self.hold)
            .filter(|hold| hold.get() < 0x8000)
            .ok_or_else(|| read.refused(Why::Range))
    }
}

impl<'a> FrameList<'a> {
    /// `extra_bytes` is the size of any operands following the hold and picture.
    #[must_use]
    pub const fn new(read: Reader<'a>, at: Place, extra_bytes: usize, art_bank: u8) -> Self {
        Self {
            read,
            at,
            stride: 4usize.saturating_add(extra_bytes),
            art_bank,
        }
    }

    /// The current frame or control word's place.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.at
    }

    /// Read a frame at the current place and leave the cursor at the next entry.
    ///
    /// # Errors
    /// Refuses incomplete records.
    pub fn frame(&mut self) -> Result<Frame, Refused> {
        self.read_frame(self.read.word(self.at)?)
    }

    /// A control leaves the cursor at its place so the caller can read its operands.
    ///
    /// # Errors
    /// Refuses an incomplete entry.
    pub fn entry(&mut self) -> Result<Entry, Refused> {
        let first = self.read.word(self.at)?;
        if first < 0x8000 {
            self.read_frame(first).map(Entry::Frame)
        } else {
            Ok(Entry::Control(first))
        }
    }

    fn read_frame(&mut self, hold: u16) -> Result<Frame, Refused> {
        let pointer = self.read.word(self.read.advance(self.at, 2)?)?;
        self.at = self.read.advance(self.at, self.stride)?;
        Ok(Frame {
            hold,
            picture: Place::new(self.art_bank, pointer),
        })
    }
}
