use super::draws::{Draw, Pieces, Placing, SlotsUsed};

use super::table::{Next, Placement, Rules, SlotIndex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub placements: Vec<Placement>,
    pub unshown: Pieces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastTheReach;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCursor;

impl SlotsUsed {
    pub(crate) fn place(
        &mut self,
        rules: Rules,
        mode: Placing,
    ) -> Result<Option<Placement>, PastTheReach> {
        let placement = match (rules.slots.next(*self), mode) {
            (Next::Free(slot), _) => Placement::Slot(slot),
            (Next::PastTheEnd(_) | Next::AtTheReach, Placing::Capped) => return Ok(None),
            (Next::PastTheEnd(setting), _) => Placement::Beyond(setting),
            (Next::AtTheReach, _) => return Err(PastTheReach),
        };
        *self = match mode {
            Placing::Wrapping => Self(rules.slots.wrapped(*self, 1).get()),
            Placing::Capped | Placing::Lone => Self(self.0.strict_add(1)),
        };
        Ok(Some(placement))
    }

    pub const fn restore(rules: Rules, raw: u16) -> Result<Self, InvalidCursor> {
        Self(raw).checked(rules)
    }

    pub(crate) const fn checked(self, rules: Rules) -> Result<Self, InvalidCursor> {
        let Self(raw) = self;
        if raw <= rules.slots.reach() {
            Ok(self)
        } else {
            Err(InvalidCursor)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenSlots {
    pub first: SlotIndex,
    pub last: SlotIndex,
}

impl HiddenSlots {
    #[must_use]
    pub fn contains(self, slot: SlotIndex) -> bool {
        (self.first..=self.last).contains(&slot)
    }
}

pub const fn begin_frame(used: &mut SlotsUsed) {
    *used = SlotsUsed::NONE;
}

pub fn draw(rules: Rules, used: &mut SlotsUsed, draw: Draw) -> Result<Drawn, PastTheReach> {
    let Pieces(requested) = draw.pieces();
    let placing = draw.placing();
    let mut placements = Vec::new();
    for shown in 0..requested {
        let Some(placement) = used.place(rules, placing)? else {
            return Ok(Drawn {
                placements,
                unshown: Pieces(requested.strict_sub(shown)),
            });
        };
        placements.push(placement);
    }
    Ok(Drawn {
        placements,
        unshown: Pieces(0),
    })
}

pub const fn finish_frame(rules: Rules, used: &mut SlotsUsed) -> Option<HiddenSlots> {
    let hidden = match rules.slots.next(*used) {
        Next::Free(first) => Some(HiddenSlots {
            first,
            last: SlotIndex(rules.slots.slots().strict_sub(1)),
        }),
        Next::PastTheEnd(_) | Next::AtTheReach => None,
    };
    *used = SlotsUsed::NONE;
    hidden
}

pub const fn finish_checked(
    rules: Rules,
    used: &mut SlotsUsed,
) -> Result<Option<HiddenSlots>, InvalidCursor> {
    match used.checked(rules) {
        Ok(_) => Ok(finish_frame(rules, used)),
        Err(invalid) => Err(invalid),
    }
}
