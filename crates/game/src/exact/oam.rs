//! The sprite buffer: each piece the sprite budget places, as the original's OAM bytes.
//!
//! Where each piece goes, and which entries show nothing once a frame's drawing ends, is the
//! sprite budget's (`crate::production::sprite_budget`); this module writes the bytes there.
//!
//! A piece's place is reduced to what an entry holds: X to nine bits (the low table's byte and
//! the high table's ninth bit), Y to eight. So a piece far off screen wraps back into view
//! where the original's would.

use core::ops::{Range, RangeInclusive};

use crate::intent::{Placing, ScreenPoint, SpriteDraw, SpritePiece};
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, OAM_HIGH_BYTES, OAM_SPRITES, Oam, OamEntry};
use data::spritemap::{SpriteSize, Spritemap};
use game_sprite_budget::{Placement, SettingIndex, SlotIndex};
use types::Pair;
use types::sprite_budget::Placing as Budget;

/// The Y of a hidden sprite: line 240, below the picture. Only Y moves, so a hidden entry
/// keeps the tile and attributes the buffer last held.
pub const HIDDEN_Y: u8 = 240;

/// Where a picture's hidden piece is written: X `180h`, Y `E0h`, keeping its slot (bank `$81`
/// log, add spritemap to OAM `$81:879F`). Which pieces hide is the drawing domain's.
pub const PARKED: ScreenPoint = Pair { x: 0x180, y: 0xe0 };

impl NmiBatch {
    /// Bank `$80` log, clear high OAM `$80:8B1A`: every sprite's X ninth bit and size bit.
    pub const fn clear_high_oam(&mut self) {
        self.oam.high = [0; OAM_HIGH_BYTES];
    }

    /// Append a room-effect picture whose origin can be up to 128 pixels beyond the display.
    /// A piece above or below the 256-line span keeps its slot, X and attributes, with Y hidden.
    ///
    /// # Errors
    /// [`Refusal`] when the sprite budget can't place the picture.
    pub fn draw_room_effect(
        &mut self,
        picture: &Spritemap,
        origin: ScreenPoint,
    ) -> Result<(), Refusal> {
        let mut draw = SpriteDraw::default();
        draw.place(picture, origin);
        for piece in &mut draw.pieces {
            if u8::try_from(piece.at.y).is_err() {
                piece.at.y = i32::from(HIDDEN_Y);
            }
        }
        self.draw_sprites(Budget::Wrapping, &draw)
    }
}

/// A placement the encoder can't write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unencodable {
    /// A picture's piece placed past the table's end with its X ninth bit or size bit set. The
    /// original's writer reads its high-table index from past its bit tables there, and makes a
    /// stray write elsewhere in memory.
    StrayWrite,
    /// A slot or setting past the console's sprite table.
    OutsideTheTable,
}

impl Oam {
    /// Clear the first entry's coordinates as a direct OAM word write.
    pub(crate) const fn clear_first_position(&mut self) {
        if let Some(first) = self.low.first_mut() {
            first.x = 0;
            first.y = 0;
        }
    }

    /// Whether `piece` can be written at `placement`.
    pub(crate) fn encodable(piece: &SpritePiece, placement: Placement) -> Result<(), Unencodable> {
        match placement {
            Placement::Slot(slot) if usize::from(slot.get()) < OAM_SPRITES => Ok(()),
            Placement::Beyond(setting) if setting_bytes(setting).end <= OAM_HIGH_BYTES => {
                if high_bits(piece) == 0 {
                    Ok(())
                } else {
                    Err(Unencodable::StrayWrite)
                }
            }
            Placement::Slot(_) | Placement::Beyond(_) => Err(Unencodable::OutsideTheTable),
        }
    }

    /// Write `piece` at `placement`, which [`Self::encodable`] accepts.
    ///
    /// In a slot: its low-table entry, and for a picture's piece its X ninth bit and size bit,
    /// set and never cleared (clear high OAM cleared them for the frame; bank `$81` log, add
    /// spritemap to OAM `$81:89AE` and `$81:8AB8`). A lone piece writes the low table only, so
    /// its X ninth bit is dropped and its size is the high table's (bank `$90` log, `$90:868D`
    /// and `$90:8AC5`). Past the table's end: the entry's four bytes at the setting's four
    /// high-table bytes.
    pub(crate) fn write(&mut self, piece: &SpritePiece, placement: Placement) {
        let entry = low_entry(piece);
        match placement {
            Placement::Slot(slot) => {
                let index = usize::from(slot.get());
                if let Some(low) = self.low.get_mut(index) {
                    *low = entry;
                }
                if let Some(byte) = self.high.get_mut(index / 4) {
                    *byte |= high_bits(piece) << ((index % 4).wrapping_mul(2));
                }
            }
            Placement::Beyond(setting) => {
                if let Some(bytes) = self.high.get_mut(setting_bytes(setting)) {
                    bytes.copy_from_slice(&[entry.x, entry.y, entry.tile, entry.attributes]);
                }
            }
        }
    }

    /// Write an X word into the slot's entry: its low byte as X and its high byte, 0, as Y.
    pub(crate) fn write_x(&mut self, slot: SlotIndex, x: u8) -> Result<(), Unencodable> {
        let entry = self
            .low
            .get_mut(usize::from(slot.get()))
            .ok_or(Unencodable::OutsideTheTable)?;
        entry.x = x;
        entry.y = 0;
        Ok(())
    }

    /// Hide each of `slots`: only Y moves, so a hidden entry keeps the tile and attributes the
    /// buffer last held. Bank `$80` log, finalise OAM `$80:896E`.
    pub(crate) fn hide(&mut self, slots: RangeInclusive<u16>) {
        let (first, last) = (usize::from(*slots.start()), usize::from(*slots.end()));
        if let Some(hidden) = self.low.get_mut(first..=last) {
            for entry in hidden {
                entry.y = HIDDEN_Y;
            }
        }
    }
}

/// A setting's bytes in the high table: one 4-byte entry's worth.
const SETTING_BYTES: usize = 4;

/// A setting's bytes in the high table.
fn setting_bytes(setting: SettingIndex) -> Range<usize> {
    let start = usize::from(setting.get()).saturating_mul(SETTING_BYTES);
    start..start.saturating_add(SETTING_BYTES)
}

/// A piece's two high-table bits: its X ninth bit, then its size. A lone piece has none.
fn high_bits(piece: &SpritePiece) -> u8 {
    match piece.placing {
        Placing::Mapped(size) => {
            let [_, x_high, ..] = piece.at.x.to_le_bytes();
            (x_high & 1) | (u8::from(size == SpriteSize::Large) << 1)
        }
        Placing::Lone => 0,
    }
}

/// A piece's low-table entry: the low bytes of its X and Y, and its tile and attributes word.
fn low_entry(piece: &SpritePiece) -> OamEntry {
    let [x, ..] = piece.at.x.to_le_bytes();
    let [y, ..] = piece.at.y.to_le_bytes();
    let [tile, attributes] = piece.look.word().to_le_bytes();
    OamEntry {
        x,
        y,
        tile,
        attributes,
    }
}

#[cfg(test)]
mod tests;
