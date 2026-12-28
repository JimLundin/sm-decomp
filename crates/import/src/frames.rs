use crate::reader::{Place, Reader, Refused, Why};
use data::assets::samus::{SpriteId, SpriteSheet};
use data::spritemap::Spritemap;
use std::num::NonZeroU16;
use types::program::Frames;

pub struct FinishedSheet {
    pub sheet: SpriteSheet,
    pub places: Vec<Place>,
}

pub struct SheetBuilder<'a> {
    read: Reader<'a>,
    places: Vec<Place>,
    sheet: SpriteSheet,
}

impl SheetBuilder<'_> {
    #[must_use]
    pub fn new(read: Reader<'_>) -> SheetBuilder<'_> {
        SheetBuilder {
            read,
            places: Vec::new(),
            sheet: SpriteSheet::default(),
        }
    }

    pub fn picture(&mut self, at: Place, record: &str) -> Result<SpriteId, Refused> {
        let read = self.read.record(record);
        let existing = self.places.iter().position(|&place| place == at);
        let append_index = self.places.len();
        let index = existing.unwrap_or(append_index);
        let id = SpriteId(u16::try_from(index).map_err(|_| read.refused(Why::Range))?);
        if existing.is_none() {
            self.sheet.sprites.push(read.spritemap(at)?);
            self.places.push(at);
        }
        Ok(id)
    }

    #[must_use]
    pub fn get(&self, id: SpriteId) -> Option<&Spritemap> {
        self.sheet.sprite(id)
    }

    #[must_use]
    pub fn finish(self) -> FinishedSheet {
        FinishedSheet {
            sheet: self.sheet,
            places: self.places,
        }
    }

    pub fn drawing(&mut self, at: Place, record: &str) -> Result<SpriteId, Refused> {
        let id = self.picture(at, record)?;
        self.get(id)
            .filter(|map| (1..=128).contains(&map.entries.len()))
            .map(|_| id)
            .ok_or_else(|| Refused::new(record, Why::Range))
    }
}

pub struct Frame {
    pub hold: u16,
    pub picture: Place,
}

pub enum Entry {
    Frame(Frame),
    Control(u16),
}

pub struct FrameList<'a> {
    read: Reader<'a>,
    at: Place,
    stride: usize,
    art_bank: u8,
}

impl Frame {
    pub fn duration(&self, read: Reader<'_>) -> Result<NonZeroU16, Refused> {
        NonZeroU16::new(self.hold)
            .filter(|hold| hold.get() < 0x8000)
            .ok_or_else(|| read.refused(Why::Range))
    }
    pub(crate) fn frames(&self, read: Reader<'_>) -> Result<Frames, Refused> {
        Frames::new(self.duration(read)?.get()).ok_or_else(|| read.refused(Why::Range))
    }
}

impl FrameList<'_> {
    #[must_use]
    pub const fn new(
        read: Reader<'_>,
        at: Place,
        extra_bytes: usize,
        art_bank: u8,
    ) -> FrameList<'_> {
        FrameList {
            read,
            at,
            stride: 4usize.saturating_add(extra_bytes),
            art_bank,
        }
    }

    #[must_use]
    pub const fn place(&self) -> Place {
        self.at
    }

    pub(crate) fn words<const N: usize>(&mut self) -> Result<[u16; N], Refused> {
        let words = self.read.word_array(self.at)?;
        self.at = self.read.advance(self.at, 2usize.saturating_mul(N))?;
        Ok(words)
    }

    pub(crate) fn expect_words<const N: usize>(
        &mut self,
        expected: [u16; N],
    ) -> Result<(), Refused> {
        if self.words()? == expected {
            Ok(())
        } else {
            Err(self.read.refused(Why::Layout))
        }
    }

    pub fn frame(&mut self) -> Result<Frame, Refused> {
        self.read_frame(self.read.word(self.at)?)
    }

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
