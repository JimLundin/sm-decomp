use core::ops::{Range, RangeInclusive};

use crate::intent::{Placing, ScreenPoint, SpriteDraw, SpritePiece};
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, OAM_HIGH_BYTES, OAM_SPRITES, Oam, OamEntry};
use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap};
use hud::CountdownContribution;
use player::appearance::BodyDraw;
use render::budget::Placing as Budget;
use render::budget::{Placement, Rules, SettingIndex, SlotIndex, SlotsUsed};
use render::sprite::{
    self, SpriteContribution, SpriteDrawRequest, SpriteFigure, SpriteFrame, SpriteFrameOrder,
    SpriteLayer, SpritePlacedPiece,
};
use types::Pair;

pub const HIDDEN_Y: u8 = 240;

#[derive(Clone, Copy, Debug)]
pub enum RidleyBodySink {
    Encode,
    Discard,
}

impl RidleyBodySink {
    pub(crate) fn write<T, E>(
        self,
        draw: Option<&T>,
        encode: impl FnOnce(&T) -> Result<(), E>,
    ) -> Result<(), E> {
        match (self, draw) {
            (Self::Encode, Some(draw)) => encode(draw),
            (Self::Encode | Self::Discard, _) => Ok(()),
        }
    }
}

pub(crate) fn clear_high_oam_slots(oam: &mut Oam, slots: Range<usize>) {
    for index in slots {
        if let Some(high) = oam.high.get_mut(index / 4) {
            *high &= !(3 << ((index % 4).wrapping_mul(2)));
        }
    }
}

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
        check_placed(&frame.pieces)?;
        self.clear_high_oam();
        self.write_placed(&frame.pieces);
        if let Some(hidden) = frame.hidden {
            self.oam.hide(hidden.first.get()..=hidden.last.get());
        }
        self.sprites = SlotsUsed::NONE;
        Ok(())
    }

    pub(crate) fn append_sprite_writes(
        &mut self,
        contribution: &SpriteContribution,
    ) -> Result<(), Refusal> {
        check_placed(&contribution.pieces)?;
        self.write_placed(&contribution.pieces);
        self.sprites = contribution.next;
        Ok(())
    }

    pub(crate) fn append_archived_visits(
        &mut self,
        visits: &[SpriteDraw],
        layer: SpriteLayer,
    ) -> Result<(), Refusal> {
        for visit in visits {
            self.append_archived_draw(visit, Budget::Wrapping, layer)?;
        }
        Ok(())
    }

    pub(crate) fn append_archived_draw(
        &mut self,
        picture: &SpriteDraw,
        mode: Budget,
        layer: SpriteLayer,
    ) -> Result<(), Refusal> {
        let runs = picture.runs(mode).map_err(|_| Refusal::Pieces)?;
        let figures = runs
            .into_iter()
            .map(|(draw, pieces)| Some((draw.placing(), archived_figure(pieces)?)))
            .collect::<Option<Vec<_>>>()
            .ok_or(Refusal::Pieces)?;
        let requests: Vec<_> = figures
            .iter()
            .map(|(mode, figure)| {
                SpriteDrawRequest::unclipped(layer, figure, Pair { x: 0, y: 0 }, *mode)
            })
            .collect();
        let order = SpriteFrameOrder::only(layer);
        let placed = sprite::contribution(Rules::REFERENCE, &order, self.sprites, &requests)
            .map_err(|_| Refusal::PastTheReach)?;
        self.append_sprite_writes(&placed)
    }

    pub(crate) fn append_body(&mut self, groups: &[BodyDraw]) -> Result<(), Refusal> {
        let order = SpriteFrameOrder::new(vec![SpriteLayer::Samus]).ok_or(Refusal::Pieces)?;
        for draw in groups {
            let group = draw.sprite_group().ok_or(Refusal::Pieces)?;
            let placed =
                sprite::contribution(Rules::REFERENCE, &order, self.sprites, &[group.request()])
                    .map_err(|_| Refusal::PastTheReach)?;
            self.append_sprite_writes(&placed)?;
        }
        Ok(())
    }

    fn write_placed(&mut self, pieces: &[SpritePlacedPiece]) {
        for piece in pieces {
            let [x, _] = piece.column.to_le_bytes();
            let look = SpriteAttributes {
                tile: piece.look.picture.get(),
                palette: piece.look.colour_row.get(),
                priority: piece.look.priority.get(),
                flip: piece.look.flip,
            };
            let entry = low_entry(x, piece.row, look);
            self.oam
                .write_entry(piece.placement, entry, placed_high(piece));
        }
    }
}

fn archived_figure(pieces: &[SpritePiece]) -> Option<SpriteFigure> {
    SpriteFigure::new(
        pieces
            .iter()
            .copied()
            .map(SpritePiece::wrapping_piece)
            .collect::<Option<_>>()?,
    )
}

fn check_placed(pieces: &[SpritePlacedPiece]) -> Result<(), Refusal> {
    for piece in pieces {
        Oam::check_destination(piece.placement, placed_high(piece))
            .map_err(Refusal::Unencodable)?;
    }
    Ok(())
}

fn placed_high(piece: &SpritePlacedPiece) -> u8 {
    if piece.mode == Budget::Lone {
        return 0;
    }
    let [_, x_high] = piece.column.to_le_bytes();
    mapped_high(
        x_high,
        u8::from(piece.look.size == sprite::SpriteSize::Large),
    )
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
        Self::check_destination(placement, high_bits(piece))
    }

    fn check_destination(placement: Placement, high: u8) -> Result<(), Unencodable> {
        match placement {
            Placement::Slot(slot) if usize::from(slot.get()) < OAM_SPRITES => Ok(()),
            Placement::Beyond(setting) if setting_bytes(setting).end > OAM_HIGH_BYTES => {
                Err(Unencodable::OutsideTheTable)
            }
            Placement::Beyond(_) if high == 0 => Ok(()),
            Placement::Beyond(_) => Err(Unencodable::StrayWrite),
            Placement::Slot(_) => Err(Unencodable::OutsideTheTable),
        }
    }

    pub(crate) fn write(&mut self, piece: &SpritePiece, placement: Placement) {
        let [x, ..] = piece.at.x.to_le_bytes();
        let [y, ..] = piece.at.y.to_le_bytes();
        self.write_entry(placement, low_entry(x, y, piece.look), high_bits(piece));
    }

    fn write_entry(&mut self, placement: Placement, entry: OamEntry, high: u8) {
        match placement {
            Placement::Slot(slot) => self.write_slot(slot, entry, high),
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

const SETTING_BYTES: usize = 4;

fn setting_bytes(setting: SettingIndex) -> Range<usize> {
    let start = usize::from(setting.get()).saturating_mul(SETTING_BYTES);
    start..start.saturating_add(SETTING_BYTES)
}

fn high_bits(piece: &SpritePiece) -> u8 {
    match piece.placing {
        Placing::Mapped(size) => {
            let [_, x_high, ..] = piece.at.x.to_le_bytes();
            mapped_high(x_high, u8::from(size == SpriteSize::Large))
        }
        Placing::Lone => 0,
    }
}

const fn mapped_high(column: u8, size: u8) -> u8 {
    (column & 1) | (size << 1)
}

fn low_entry(x: u8, y: u8, look: SpriteAttributes) -> OamEntry {
    let [tile, attributes] = look.word().to_le_bytes();
    OamEntry {
        x,
        y,
        tile,
        attributes,
    }
}

pub(crate) type ClockSprite = [u8; 5];

pub(crate) fn clock(picture: CountdownContribution) -> Result<Option<Vec<ClockSprite>>, Refusal> {
    match picture {
        CountdownContribution::Kept => Ok(None),
        CountdownContribution::Absent => Ok(Some(Vec::new())),
        CountdownContribution::Placed(contribution) => {
            let mut batch = NmiBatch::default();
            batch.append_sprite_writes(&contribution)?;
            Ok(Some(
                timer_sprites(&batch)
                    .take(contribution.pieces.len())
                    .collect(),
            ))
        }
    }
}

fn timer_sprites(batch: &NmiBatch) -> impl Iterator<Item = ClockSprite> + '_ {
    batch
        .oam
        .low
        .as_chunks::<4>()
        .0
        .iter()
        .zip(batch.oam.high)
        .flat_map(|(entries, bits)| {
            entries.iter().enumerate().map(move |(i, entry)| {
                let high = (bits >> i.wrapping_mul(2)) & 3;
                [entry.x, entry.y, entry.tile, entry.attributes, high]
            })
        })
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
