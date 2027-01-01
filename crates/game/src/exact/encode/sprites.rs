use core::ops::Range;

use crate::intent::{SpriteDraw, SpritePiece};
use crate::production::played::clock_picture::ClockPiece;
use crate::production::sprite_budget::Refusal;
use crate::state::video::{NmiBatch, OAM_HIGH_BYTES, OAM_SPRITES, Oam, OamEntry};
use data::assets::actors::BASE_COLOURS;
use data::spritemap::SpriteAttributes;
use player::appearance::BodyDraw;
use render::OwnerSets;
use render::budget::{
    self, Draw, HiddenSlots, PictureRun, Placement, Rules, SettingIndex, SlotIndex, SlotsUsed,
};
use render::sprite::{
    self, PlanePosition, SpriteContribution, SpriteContributionRefused, SpriteDrawRequest,
    SpriteFigure, SpriteFrame, SpriteFrameInputs, SpriteFrameOrder, SpriteLayer, SpritePlacedPiece,
};
use types::Pair;

pub const HIDDEN_Y: u8 = 240;

const HIGH_BYTE_LANES: usize = OAM_SPRITES / OAM_HIGH_BYTES;
const HIGH_SLOT_BITS: usize = 2;
const HIGH_SLOT_MASK: u8 = (1 << HIGH_SLOT_BITS) - 1;
const OFFSCREEN_COLUMN: i16 = -255;
const NEGATIVE_COLUMNS: u8 = 0x55;

const fn high_slot_shift(index: usize) -> usize {
    (index % HIGH_BYTE_LANES).strict_mul(HIGH_SLOT_BITS)
}

fn clear_high_slots(oam: &mut Oam, slots: Range<usize>) {
    for index in slots {
        if let Some(high) = oam.high.get_mut(index / HIGH_BYTE_LANES) {
            *high &= !(HIGH_SLOT_MASK << high_slot_shift(index));
        }
    }
}

struct ArchivedFigure {
    placing: budget::Placing,
    figure: SpriteFigure,
}

impl ArchivedFigure {
    fn prepare(draw: Draw, pieces: Vec<SpritePiece>) -> Option<Self> {
        let placing = draw.placing();
        let figure = SpriteFigure::new(
            pieces
                .into_iter()
                .map(SpritePiece::wrapping_piece)
                .collect::<Option<Vec<sprite::SpritePiece>>>()?,
            Vec::new(),
        )?;
        Some(Self { placing, figure })
    }
}

impl NmiBatch {
    pub const fn clear_high_oam(&mut self) {
        self.oam.clear_high();
    }

    pub fn write_sprite_frame(&mut self, frame: &SpriteFrame) -> Result<(), Refusal> {
        check_frame(frame)?;
        check_table(frame.rules)?;
        self.check_sprite_rules(frame.rules)?;
        self.clear_high_oam();
        self.write_placed(&frame.writes);
        self.restart_sprites();
        self.hide_unused_sprites(frame.hidden);
        Ok(())
    }

    pub(crate) fn prepare_sprite_frame(&mut self, frame: &SpriteFrame) -> Result<(), Refusal> {
        self.write_sprite_frame(frame)?;
        self.hide_sprite_tail();
        Ok(())
    }

    fn check_sprite_rules(&self, rules: Rules) -> Result<(), Refusal> {
        if self.sprites.rules == rules {
            Ok(())
        } else {
            Err(Refusal::InvalidCursor)
        }
    }

    pub(crate) fn check_sprite_table(&self) -> Result<(), Refusal> {
        check_table(self.sprites.rules)
    }

    pub(crate) fn hide_unused_sprites(&mut self, hidden: Option<HiddenSlots>) {
        let range =
            hidden.map(|slots| usize::from(slots.first.get())..=usize::from(slots.last.get()));
        let entries = range.and_then(|indices| self.oam.low.get_mut(indices));
        for entry in entries.into_iter().flatten() {
            entry.hide();
        }
    }

    pub(crate) fn hide_sprite_tail(&mut self) {
        let end = usize::from(self.sprites.rules.slots.slots());
        let [x, _] = OFFSCREEN_COLUMN.to_le_bytes();
        for entry in self.oam.low.iter_mut().skip(end) {
            *entry = OamEntry {
                x,
                y: HIDDEN_Y,
                ..*entry
            };
        }
        for high in self.oam.high.iter_mut().skip(end / HIGH_BYTE_LANES) {
            *high = NEGATIVE_COLUMNS;
        }
    }

    pub fn append_sprite_request(
        &mut self,
        sets: &OwnerSets,
        request: &SpriteDrawRequest,
    ) -> Result<(), Refusal> {
        let placed = self.plan_sprite_layer(sets, request.layer, core::slice::from_ref(request))?;
        self.append_sprite_writes(&placed)
    }

    pub(crate) fn append_requests(
        &mut self,
        sets: &OwnerSets,
        requests: &[SpriteDrawRequest],
    ) -> Result<(), Refusal> {
        let mut prepared = Self {
            oam: self.oam,
            sprites: self.sprites,
            ..Self::default()
        };
        for request in requests {
            prepared.append_sprite_request(sets, request)?;
        }
        self.oam = prepared.oam;
        self.sprites = prepared.sprites;
        Ok(())
    }

    pub(crate) fn append_sprite_writes(
        &mut self,
        contribution: &SpriteContribution,
    ) -> Result<(), Refusal> {
        self.write_sprite_group(contribution, 0..0)
    }

    pub fn write_sprite_group(
        &mut self,
        contribution: &SpriteContribution,
        reset: Range<usize>,
    ) -> Result<(), Refusal> {
        self.check_sprite_rules(contribution.rules)?;
        self.check_sprite_table()?;
        check_placed(contribution.rules, &contribution.writes)?;
        let SlotsUsed(next_slots) = contribution.next;
        if reset.start > reset.end || reset.end > usize::from(self.sprites.rules.slots.slots()) {
            Err(Refusal::Unencodable(Unencodable::OutsideTheTable))
        } else {
            let next = SlotsUsed::restore(self.sprites.rules, next_slots)
                .map_err(|_| Refusal::InvalidCursor)?;
            clear_high_slots(&mut self.oam, reset);
            self.write_placed(&contribution.writes);
            self.reserve_sprites(next);
            Ok(())
        }
    }

    pub(crate) fn append_archived_visits(
        &mut self,
        visits: &[SpriteDraw],
        layer: SpriteLayer,
    ) -> Result<(), Refusal> {
        for visit in visits {
            let group = self.plan_sprite_draw(visit, budget::Placing::Wrapping, layer)?;
            self.append_sprite_writes(&group)?;
        }
        Ok(())
    }

    pub(crate) fn plan_sprite_draw(
        &self,
        picture: &SpriteDraw,
        mode: budget::Placing,
        layer: SpriteLayer,
    ) -> Result<SpriteContribution, Refusal> {
        let runs = picture.runs(mode).map_err(|_| Refusal::Pieces)?;
        let figures = runs
            .into_iter()
            .map(|PictureRun { draw, pieces }| ArchivedFigure::prepare(draw, pieces))
            .collect::<Option<Vec<ArchivedFigure>>>()
            .ok_or(Refusal::Pieces)?;
        let origin = Pair { x: 0, y: 0 };
        let requests = figures
            .into_iter()
            .map(|group| SpriteDrawRequest::unclipped(layer, group.figure, origin, group.placing))
            .collect::<Vec<SpriteDrawRequest>>();
        self.plan_sprite_layer(&BASE_COLOURS, layer, &requests)
    }

    fn plan_sprite_layer(
        &self,
        sets: &OwnerSets,
        layer: SpriteLayer,
        requests: &[SpriteDrawRequest],
    ) -> Result<SpriteContribution, Refusal> {
        let order = SpriteFrameOrder::only(layer);
        sprite::contribution(
            SpriteFrameInputs {
                rules: self.sprites.rules,
                sets,
            },
            &order,
            self.sprites.used,
            requests,
        )
        .map_err(|error| plan_refusal(&error))
    }

    pub(crate) fn append_body(&mut self, groups: &[BodyDraw]) -> Result<(), Refusal> {
        for draw in groups {
            let group = draw.sprite_group().ok_or(Refusal::Pieces)?;
            self.append_sprite_request(&BASE_COLOURS, &group.request())?;
        }
        Ok(())
    }

    fn write_placed(&mut self, pieces: &[SpritePlacedPiece]) {
        for piece in pieces {
            let PlanePosition { column, row } = piece.decoded.encoded_position();
            let [x, _] = column.to_le_bytes();
            let look = attributes(piece.look);
            let entry = low_entry(x, row, look);
            self.oam
                .write_entry(piece.placement, entry, placed_high(piece));
        }
    }
}

const fn plan_refusal(reason: &SpriteContributionRefused) -> Refusal {
    match reason {
        SpriteContributionRefused::InvalidCursor(_) => Refusal::InvalidCursor,
        SpriteContributionRefused::NoOwnerSet(error) => Refusal::NoOwnerSet(*error),
        SpriteContributionRefused::PastTheReach { .. } => Refusal::PastTheReach,
    }
}

pub(crate) const fn attributes(look: sprite::SpriteLook) -> SpriteAttributes {
    SpriteAttributes {
        tile: look.picture.get(),
        palette: look.colour_row.get(),
        priority: look.priority.get(),
        flip: look.flip,
    }
}

fn check_table(rules: Rules) -> Result<(), Refusal> {
    if usize::from(rules.slots.slots()) > OAM_SPRITES {
        Err(Refusal::Unencodable(Unencodable::OutsideTheTable))
    } else {
        Ok(())
    }
}

fn check_frame(frame: &SpriteFrame) -> Result<(), Refusal> {
    match frame.refusal() {
        Some(_) => Err(Refusal::PastTheReach),
        None => {
            check_placed(frame.rules, &frame.writes)?;
            check_hidden(frame)
        }
    }
}

fn check_hidden(frame: &SpriteFrame) -> Result<(), Refusal> {
    match frame.hidden {
        Some(hidden) => {
            if hidden.first > hidden.last
                || !frame.rules.slots.contains(Placement::Slot(hidden.last))
            {
                Err(Refusal::Unencodable(Unencodable::OutsideTheTable))
            } else {
                Ok(())
            }
        }
        None => Ok(()),
    }
}

fn check_placed(rules: Rules, pieces: &[SpritePlacedPiece]) -> Result<(), Refusal> {
    for piece in pieces {
        if rules.slots.contains(piece.placement) {
            Oam::check_destination(piece.placement, placed_high(piece))
        } else {
            Err(Unencodable::OutsideTheTable)
        }
        .map_err(Refusal::Unencodable)?;
    }
    Ok(())
}

fn placed_high(piece: &SpritePlacedPiece) -> u8 {
    if piece.mode == budget::Placing::Lone {
        0
    } else {
        let column = piece.decoded.encoded_position().column;
        let [_, x_high] = column.to_le_bytes();
        mapped_high(x_high, piece.look.size)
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
            *first = OamEntry {
                x: 0,
                y: 0,
                tile: first.tile,
                attributes: first.attributes,
            };
        }
    }

    fn check_destination(placement: Placement, high: u8) -> Result<(), Unencodable> {
        match placement {
            Placement::Slot(slot) if usize::from(slot.get()) < OAM_SPRITES => Ok(()),
            Placement::Beyond(setting) if setting_bytes(setting).end > OAM_HIGH_BYTES => {
                Err(Unencodable::OutsideTheTable)
            }
            Placement::Beyond(_) => match high {
                0 => Ok(()),
                _ => Err(Unencodable::StrayWrite),
            },
            Placement::Slot(_) => Err(Unencodable::OutsideTheTable),
        }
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
        if let Some(byte) = self.high.get_mut(index / HIGH_BYTE_LANES) {
            *byte |= high << high_slot_shift(index);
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
        *entry = OamEntry {
            x,
            y: 0,
            tile: entry.tile,
            attributes: entry.attributes,
        };
        Ok(())
    }

    const fn clear_high(&mut self) {
        self.high = [0; OAM_HIGH_BYTES];
    }
}

impl OamEntry {
    const fn hide(&mut self) {
        self.y = HIDDEN_Y;
    }
}

const SETTING_BYTES: usize = 4;

fn setting_bytes(setting: SettingIndex) -> Range<usize> {
    let start = usize::from(setting.get()).saturating_mul(SETTING_BYTES);
    start..start.saturating_add(SETTING_BYTES)
}

const fn mapped_high(column: u8, size: sprite::SpriteSize) -> u8 {
    let size_bit: u8 = match size {
        sprite::SpriteSize::Small => 0,
        sprite::SpriteSize::Large => 1,
    };
    (column & 1) | (size_bit << 1)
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

pub(crate) fn planned_clock(
    contribution: hud::CountdownContribution,
) -> Result<Option<Vec<ClockPiece>>, Refusal> {
    match contribution {
        hud::CountdownContribution::Kept => Ok(None),
        hud::CountdownContribution::Absent => Ok(Some(Vec::new())),
        hud::CountdownContribution::Placed(plan) => {
            check_clock(&plan)?;
            // The clock publishes a fixed prefix. A later destination leaves a gap.
            let parked = ClockPiece {
                place: sprite::SpriteDecodedPlace::Parked,
                mode: budget::Placing::Capped,
                look: sprite::SpriteLook {
                    size: sprite::SpriteSize::Small,
                    picture: sprite::SpritePicture::FIRST,
                    colour_row: render::SpriteSet::FIRST,
                    priority: sprite::SpritePriority::BEHIND_ALL,
                    flip: types::Flip::None,
                },
            };
            let mut slots = Vec::from_iter(core::iter::repeat_n(parked, plan.writes.len()));
            for piece in plan.writes {
                let slot = piece.placement.slot().ok_or(Refusal::InvalidCursor)?;
                if let Some(destination) = slots.get_mut(usize::from(slot.get())) {
                    *destination = ClockPiece {
                        place: piece.decoded,
                        mode: piece.mode,
                        look: piece.look,
                    };
                }
            }
            Ok(Some(slots))
        }
    }
}

fn check_clock(contribution: &SpriteContribution) -> Result<(), Refusal> {
    check_table(contribution.rules)?;
    check_placed(contribution.rules, &contribution.writes)?;
    let _ = SlotsUsed::restore(contribution.rules, contribution.next.0)
        .map_err(|_| Refusal::InvalidCursor)?;
    Ok(())
}

pub struct ClockEntry {
    pub entry: OamEntry,
    pub obj_bits: u8,
}

#[must_use]
pub fn clock_entry(piece: ClockPiece) -> ClockEntry {
    let PlanePosition { column, row } = piece.place.encoded_position();
    let [x, high] = column.to_le_bytes();
    let bits = match piece.mode {
        budget::Placing::Lone => 0,
        budget::Placing::Wrapping | budget::Placing::Capped => mapped_high(high, piece.look.size),
    };
    ClockEntry {
        entry: low_entry(x, row, attributes(piece.look)),
        obj_bits: bits,
    }
}

#[cfg(test)]
mod tests;
