use core::ops::{Range, RangeInclusive};

use crate::intent::{Placing, ScreenPoint, SpriteDraw, SpritePiece};
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, OAM_HIGH_BYTES, OAM_SPRITES, Oam, OamEntry};
use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap};
use render::budget::Placing as Budget;
use render::budget::{Placement, SettingIndex, SlotIndex, SlotsUsed};
use render::sprite::{self, SpriteFrame, SpritePlacedPiece};
use types::Pair;

pub const HIDDEN_Y: u8 = 240;

impl NmiBatch {
    pub const fn clear_high_oam(&mut self) {
        self.oam.high = [0; OAM_HIGH_BYTES];
    }

    pub fn draw_room_effect(
        &mut self,
        picture: &Spritemap,
        origin: ScreenPoint,
    ) -> Result<(), Refusal> {
        let mut draw = SpriteDraw::default();
        draw.place(picture, origin);
        let outside_screen = draw
            .pieces
            .iter_mut()
            .filter(|piece| u8::try_from(piece.at.y).is_err());
        for piece in outside_screen {
            piece.at.y = i32::from(HIDDEN_Y);
        }
        self.draw_sprites(Budget::Wrapping, &draw)
    }

    pub fn write_sprite_frame(&mut self, frame: &SpriteFrame) -> Result<(), Refusal> {
        if !frame.refused.is_empty() {
            return Err(Refusal::PastTheReach);
        }
        let placed: Vec<_> = frame
            .pieces
            .iter()
            .map(|piece| (placed_piece(piece), piece.placement))
            .collect();
        for (piece, placement) in &placed {
            Oam::encodable(piece, *placement).map_err(Refusal::Unencodable)?;
        }
        self.clear_high_oam();
        for (piece, placement) in &placed {
            self.oam.write(piece, *placement);
        }
        if let Some(hidden) = frame.hidden {
            self.oam.hide(hidden.first.get()..=hidden.last.get());
        }
        self.sprites = SlotsUsed::NONE;
        Ok(())
    }
}

fn placed_piece(piece: &SpritePlacedPiece) -> SpritePiece {
    SpritePiece {
        at: Pair {
            x: i32::from(piece.column),
            y: i32::from(piece.row),
        },
        look: SpriteAttributes {
            tile: piece.picture.get(),
            palette: piece.colour_row.get(),
            priority: piece.priority.get(),
            flip: piece.flip,
        },
        placing: Placing::Mapped(match piece.size {
            sprite::SpriteSize::Small => SpriteSize::Small,
            sprite::SpriteSize::Large => SpriteSize::Large,
        }),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unencodable {
    StrayWrite,
    OutsideTheTable,
}

impl Oam {
    pub(crate) const fn clear_first_position(&mut self) {
        if let Some(first) = self.low.first_mut() {
            first.x = 0;
            first.y = 0;
        }
    }

    pub(crate) fn encodable(piece: &SpritePiece, placement: Placement) -> Result<(), Unencodable> {
        match placement {
            Placement::Slot(slot) if usize::from(slot.get()) < OAM_SPRITES => Ok(()),
            Placement::Beyond(setting) if setting_bytes(setting).end <= OAM_HIGH_BYTES => {
                encode_beyond(piece)
            }
            Placement::Slot(_) | Placement::Beyond(_) => Err(Unencodable::OutsideTheTable),
        }
    }

    pub(crate) fn write(&mut self, piece: &SpritePiece, placement: Placement) {
        let entry = low_entry(piece);
        match placement {
            Placement::Slot(slot) => self.write_slot(slot, entry, high_bits(piece)),
            Placement::Beyond(setting) => self.write_beyond(setting, entry),
        }
    }

    fn write_slot(&mut self, slot: SlotIndex, entry: OamEntry, high: u8) {
        let index = usize::from(slot.get());
        if let Some(low) = self.low.get_mut(index) {
            *low = entry;
        }
        if let Some(byte) = self.high.get_mut(index / 4) {
            *byte |= high << ((index % 4).wrapping_mul(2));
        }
    }

    fn write_beyond(&mut self, setting: SettingIndex, entry: OamEntry) {
        if let Some(bytes) = self.high.get_mut(setting_bytes(setting)) {
            bytes.copy_from_slice(&[entry.x, entry.y, entry.tile, entry.attributes]);
        }
    }

    pub(crate) fn write_x(&mut self, slot: SlotIndex, x: u8) -> Result<(), Unencodable> {
        let entry = self
            .low
            .get_mut(usize::from(slot.get()))
            .ok_or(Unencodable::OutsideTheTable)?;
        entry.x = x;
        entry.y = 0;
        Ok(())
    }

    pub(crate) fn hide(&mut self, slots: RangeInclusive<u16>) {
        let (first, last) = (usize::from(*slots.start()), usize::from(*slots.end()));
        let Some(hidden) = self.low.get_mut(first..=last) else {
            return;
        };
        for entry in hidden {
            entry.y = HIDDEN_Y;
        }
    }
}

fn encode_beyond(piece: &SpritePiece) -> Result<(), Unencodable> {
    if high_bits(piece) == 0 {
        Ok(())
    } else {
        Err(Unencodable::StrayWrite)
    }
}

const SETTING_BYTES: usize = 4;

fn setting_bytes(setting: SettingIndex) -> Range<usize> {
    let start = usize::from(setting.get()).saturating_mul(SETTING_BYTES);
    start..start.saturating_add(SETTING_BYTES)
}

fn high_bits(piece: &SpritePiece) -> u8 {
    match piece.placing {
        Placing::Mapped(size) => {
            let [_, x_high, ..] = piece.at.x.to_le_bytes();
            (x_high & 1) | (u8::from(size == SpriteSize::Large) << 1)
        }
        Placing::Lone => 0,
    }
}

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

pub(crate) fn place_flight_pieces(drawn: &mut SpriteDraw, palette: u8) {
    for piece in &mut drawn.pieces {
        piece.look.palette = palette;
        if !(-32..224).contains(&piece.at.y) {
            piece.at = Pair { x: 384, y: 224 };
        }
    }
}
