use super::{
    PlanePosition, SpriteContribution, SpriteFrame, SpriteLook, SpritePlacedPiece, SpriteSize,
};
use crate::{
    budget::{self, HiddenSlots, Placement, Placing, Rules, SlotsUsed},
    piece::PLANE_COLUMNS,
};
use serde::{Deserialize, Serialize};
use types::Flip;

const HALF: u16 = 256;
const HIDDEN_ROW: u8 = 240;
const GROUP: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteEntry {
    pub column: u16,
    pub row: u8,
    pub look: SpriteLook,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteSettings<'a> {
    Fresh,
    Carry,
    Reset(&'a [u16]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SpriteTableError {
    #[error("sprite table and plan dimensions disagree")]
    Dimensions,
    #[error("sprite destination or column outside the table or plane")]
    Outside,
    #[error("sprite budget refused the draw or cursor")]
    Reach,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SavedTable")]
pub struct SpriteTable {
    rules: Rules,
    entries: Vec<SpriteEntry>,
}

#[derive(Deserialize)]
struct SavedTable {
    rules: Rules,
    entries: Vec<SpriteEntry>,
}
impl TryFrom<SavedTable> for SpriteTable {
    type Error = SpriteTableError;
    fn try_from(saved: SavedTable) -> Result<Self, Self::Error> {
        Self::restore(saved.rules, saved.entries)
    }
}

impl SpriteTable {
    pub fn restore(rules: Rules, entries: Vec<SpriteEntry>) -> Result<Self, SpriteTableError> {
        if entries.len() != usize::from(rules.slots.slots()) {
            return Err(SpriteTableError::Dimensions);
        }
        if entries.iter().any(|e| e.column >= PLANE_COLUMNS) {
            return Err(SpriteTableError::Outside);
        }
        Ok(Self { rules, entries })
    }
    #[must_use]
    pub fn entries(&self) -> &[SpriteEntry] {
        &self.entries
    }
    #[must_use]
    pub const fn rules(&self) -> Rules {
        self.rules
    }

    pub fn apply_frame(
        &mut self,
        frame: &SpriteFrame,
        settings: SpriteSettings<'_>,
    ) -> Result<(), SpriteTableError> {
        if frame.refusal().is_some() {
            return Err(SpriteTableError::Reach);
        }
        let hidden = self.cleanup(frame.rules, frame.next)?;
        if hidden != frame.hidden {
            return Err(SpriteTableError::Outside);
        }
        self.apply(&frame.writes, settings)?;
        self.hide(hidden);
        Ok(())
    }
    pub fn append(
        &mut self,
        plan: &SpriteContribution,
        settings: SpriteSettings<'_>,
    ) -> Result<(), SpriteTableError> {
        let _ = self.cleanup(plan.rules, plan.next)?;
        self.apply(&plan.writes, settings)
    }
    pub fn finish(&mut self, next: SlotsUsed) -> Result<(), SpriteTableError> {
        let hidden = self.cleanup(self.rules, next)?;
        self.hide(hidden);
        Ok(())
    }
    fn cleanup(
        &self,
        rules: Rules,
        mut next: SlotsUsed,
    ) -> Result<Option<HiddenSlots>, SpriteTableError> {
        if rules != self.rules {
            return Err(SpriteTableError::Dimensions);
        }
        budget::finish_checked(rules, &mut next).map_err(|_| SpriteTableError::Reach)
    }
    fn hide(&mut self, hidden: Option<HiddenSlots>) {
        let Some(range) = hidden else { return };
        for entry in self.entries.iter_mut().skip(usize::from(range.first.get())) {
            entry.row = HIDDEN_ROW;
        }
    }
    /// `WallJumpDustPicture` leaves the cursor and both settings in place.
    pub fn horizontal(&mut self, next: SlotsUsed, left: u8) -> Result<(), SpriteTableError> {
        let entry = self
            .entries
            .get_mut(usize::from(next.0))
            .ok_or(SpriteTableError::Outside)?;
        entry.column = (entry.column & HALF) | u16::from(left);
        entry.row = 0;
        Ok(())
    }
    fn apply(
        &mut self,
        writes: &[SpritePlacedPiece],
        settings: SpriteSettings<'_>,
    ) -> Result<(), SpriteTableError> {
        if writes.iter().any(|w| {
            !self.rules.slots.contains(w.placement)
                || w.decoded.encoded_position().column >= PLANE_COLUMNS
        }) {
            return Err(SpriteTableError::Outside);
        }
        match settings {
            SpriteSettings::Fresh => clear(&mut self.entries),
            SpriteSettings::Carry => {}
            SpriteSettings::Reset(slots) => self.reset_slots(slots)?,
        }
        for write in writes {
            self.write(write)?;
        }
        Ok(())
    }
    fn reset_slots(&mut self, slots: &[u16]) -> Result<(), SpriteTableError> {
        if slots.iter().any(|&s| s >= self.rules.slots.slots()) {
            return Err(SpriteTableError::Outside);
        }
        for &slot in slots {
            self.entries
                .get_mut(usize::from(slot))
                .ok_or(SpriteTableError::Outside)?
                .reset();
        }
        Ok(())
    }
    fn write(&mut self, write: &SpritePlacedPiece) -> Result<(), SpriteTableError> {
        let position = write.decoded.encoded_position();
        match write.placement {
            Placement::Slot(slot) => self
                .entries
                .get_mut(usize::from(slot.get()))
                .ok_or(SpriteTableError::Outside)?
                .place(position, write),
            Placement::Beyond(group) => replace_group(
                self.entries
                    .get_mut(usize::from(group.get()).strict_mul(GROUP)..)
                    .ok_or(SpriteTableError::Outside)?,
                position,
                write.look,
            ),
        }
        Ok(())
    }
}
fn clear(entries: &mut [SpriteEntry]) {
    for entry in entries {
        entry.reset();
    }
}

impl SpriteEntry {
    const fn reset(&mut self) {
        self.column %= HALF;
        self.look.size = SpriteSize::Small;
    }
    fn place(&mut self, position: PlanePosition, write: &SpritePlacedPiece) {
        let mut column = position.column;
        let mut look = write.look;
        if write.mode == Placing::Lone {
            column %= HALF;
            look.size = SpriteSize::Small;
        }
        self.column = (self.column & HALF) | column;
        self.row = position.row;
        if self.look.size == SpriteSize::Large {
            look.size = SpriteSize::Large;
        }
        self.look = look;
    }
}

/// `PastTheEndLandsBeyond` replaces sixteen pairs in field order. The incoming
/// size and column half are settings themselves and supply no replacement bits.
fn replace_group(entries: &mut [SpriteEntry], position: PlanePosition, look: SpriteLook) {
    const SIZE: u8 = 2;
    let colour = look.colour_row.get();
    let flip = match look.flip {
        Flip::None => 0,
        Flip::Across => 1,
        Flip::Down => 2,
        Flip::Both => 3,
    };
    let picture = look.picture.get();
    let pairs = [
        position.column.to_le_bytes()[0],
        position.row,
        picture.to_le_bytes()[0],
    ]
    .into_iter()
    .flat_map(|field| {
        (0..u8::BITS)
            .step_by(usize::from(SIZE))
            .map(move |shift| field >> shift)
    })
    .chain([
        picture.to_le_bytes()[1] | colour << 1,
        colour >> 1,
        look.priority.get(),
        flip,
    ]);
    for (entry, pair) in entries.iter_mut().zip(pairs) {
        entry.reset();
        if pair & 1 != 0 {
            entry.column |= HALF;
        }
        if pair & SIZE != 0 {
            entry.look.size = SpriteSize::Large;
        }
    }
}
