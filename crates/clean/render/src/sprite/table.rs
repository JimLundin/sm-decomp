use super::{
    frame::{SpriteContribution, SpriteFrame, SpritePlacedPiece},
    look::{SpriteLook, SpriteSize},
};
use crate::{
    budget::{self, HiddenSlots, Placement, Placing, Rules, SlotsUsed},
    piece::PLANE_COLUMNS,
};
use serde::{Deserialize, Serialize};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpriteHalf {
    Near,
    Far,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteSetting {
    pub size: SpriteSize,
    pub half: SpriteHalf,
}
pub type SpriteReplacement = [SpriteSetting; GROUP];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpritePublication<'a> {
    pub initial: SpriteSettings<'a>,
    pub replacements: &'a [SpriteReplacement],
    pub reset_before_write: &'a [usize],
}

impl<'a> From<SpriteSettings<'a>> for SpritePublication<'a> {
    fn from(initial: SpriteSettings<'a>) -> Self {
        Self {
            initial,
            replacements: &[],
            reset_before_write: &[],
        }
    }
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

#[derive(Clone, Copy)]
enum OwnerSettings {
    Reset,
    Carry,
}
impl OwnerSettings {
    fn at(index: usize, resets: &[usize]) -> Self {
        if resets.contains(&index) {
            Self::Reset
        } else {
            Self::Carry
        }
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

    pub fn apply_frame<'a>(
        &mut self,
        frame: &SpriteFrame,
        settings: impl Into<SpritePublication<'a>>,
    ) -> Result<(), SpriteTableError> {
        if frame.refusal().is_some() {
            return Err(SpriteTableError::Reach);
        }
        let hidden = self.cleanup(frame.rules, frame.next)?;
        if hidden != frame.hidden {
            return Err(SpriteTableError::Outside);
        }
        self.apply(&frame.writes, settings.into())?;
        self.hide(hidden);
        Ok(())
    }
    pub fn append<'a>(
        &mut self,
        plan: &SpriteContribution,
        settings: impl Into<SpritePublication<'a>>,
    ) -> Result<(), SpriteTableError> {
        let _ = self.cleanup(plan.rules, plan.next)?;
        self.apply(&plan.writes, settings.into())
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
        let first = match hidden {
            Some(range) => usize::from(range.first.get()),
            None => self.entries.len(),
        };
        for entry in self.entries.iter_mut().skip(first) {
            entry.hide();
        }
    }
    fn clear(&mut self) {
        for entry in &mut self.entries {
            entry.reset();
        }
    }
    pub fn horizontal(
        &mut self,
        SlotsUsed(next): SlotsUsed,
        left: u8,
    ) -> Result<(), SpriteTableError> {
        self.entries
            .get_mut(usize::from(next))
            .ok_or(SpriteTableError::Outside)?
            .horizontal(left);
        Ok(())
    }
    fn validate(
        &self,
        writes: &[SpritePlacedPiece],
        publication: SpritePublication<'_>,
    ) -> Result<(), SpriteTableError> {
        if writes.iter().any(|w| {
            !self.rules.slots.contains(w.placement)
                || w.decoded.encoded_position().column >= PLANE_COLUMNS
        }) || publication
            .reset_before_write
            .iter()
            .any(|&i| writes.get(i).and_then(|w| w.placement.slot()).is_none())
        {
            return Err(SpriteTableError::Outside);
        }
        if writes
            .iter()
            .filter(|w| matches!(w.placement, Placement::Beyond(_)))
            .count()
            != publication.replacements.len()
        {
            return Err(SpriteTableError::Dimensions);
        }
        Ok(())
    }
    fn apply(
        &mut self,
        writes: &[SpritePlacedPiece],
        publication: SpritePublication<'_>,
    ) -> Result<(), SpriteTableError> {
        let SpritePublication {
            initial,
            replacements,
            reset_before_write,
        } = publication;
        self.validate(writes, publication)?;
        match initial {
            SpriteSettings::Fresh => self.clear(),
            SpriteSettings::Carry => {}
            SpriteSettings::Reset(slots) => self.reset_slots(slots)?,
        }
        let mut groups = replacements.iter();
        for (index, write) in writes.iter().enumerate() {
            let owner = OwnerSettings::at(index, reset_before_write);
            match write.placement {
                Placement::Slot(slot) => self.place(usize::from(slot.get()), write, owner)?,
                Placement::Beyond(group) => self.replace_group(
                    usize::from(group.get()),
                    groups.next().ok_or(SpriteTableError::Dimensions)?,
                )?,
            }
        }
        Ok(())
    }
    fn place(
        &mut self,
        slot: usize,
        write: &SpritePlacedPiece,
        owner: OwnerSettings,
    ) -> Result<(), SpriteTableError> {
        let entry = self
            .entries
            .get_mut(slot)
            .ok_or(SpriteTableError::Outside)?;
        if matches!(owner, OwnerSettings::Reset) {
            entry.reset();
        }
        entry.place(write);
        Ok(())
    }
    fn replace_group(
        &mut self,
        index: usize,
        settings: &SpriteReplacement,
    ) -> Result<(), SpriteTableError> {
        let (groups, _) = self.entries.as_chunks_mut::<GROUP>();
        let entries = groups.get_mut(index).ok_or(SpriteTableError::Outside)?;
        for (entry, setting) in entries.iter_mut().zip(settings) {
            entry.replace(*setting);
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
}
impl SpriteEntry {
    const fn hide(&mut self) {
        self.row = HIDDEN_ROW;
    }
    fn horizontal(&mut self, left: u8) {
        self.column = (self.column & HALF) | u16::from(left);
        self.row = 0;
    }
    const fn reset(&mut self) {
        self.replace(SpriteSetting {
            half: SpriteHalf::Near,
            size: SpriteSize::Small,
        });
    }
    const fn replace(&mut self, setting: SpriteSetting) {
        let high = match setting.half {
            SpriteHalf::Near => 0,
            SpriteHalf::Far => HALF,
        };
        self.column = (self.column % HALF) | high;
        self.look = SpriteLook {
            size: setting.size,
            ..self.look
        };
    }
    fn place(&mut self, write: &SpritePlacedPiece) {
        let position = write.decoded.encoded_position();
        let lone = write.mode == Placing::Lone;
        let column = if lone {
            position.column % HALF
        } else {
            position.column
        };
        let size = if lone || self.look.size == SpriteSize::Large {
            self.look.size
        } else {
            write.look.size
        };
        *self = Self {
            column: (self.column & HALF) | column,
            row: position.row,
            look: SpriteLook { size, ..write.look },
        };
    }
}
