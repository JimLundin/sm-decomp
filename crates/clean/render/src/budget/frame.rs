use super::draws::{Draw, Pieces, Placing, SlotsUsed};

use super::table::{Next, Placement, Rules, SlotIndex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub placements: Vec<Placement>,
    pub unshown: Pieces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastTheReach;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("sprite cursor beyond the physical table's reach")]
pub struct InvalidCursor {
    pub raw: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "SavedCursor")]
pub struct Cursor {
    rules: Rules,
    used: SlotsUsed,
}

impl Cursor {
    pub const fn restore(rules: Rules, raw: u16) -> Result<Self, InvalidCursor> {
        match SlotsUsed::restore(rules, raw) {
            Ok(used) => Ok(Self { rules, used }),
            Err(error) => Err(error),
        }
    }

    #[must_use]
    pub const fn rules(self) -> Rules {
        self.rules
    }

    #[must_use]
    pub const fn used(self) -> SlotsUsed {
        self.used
    }

    pub(crate) fn place(&mut self, mode: Placing) -> Result<Option<Placement>, PastTheReach> {
        self.used.place(self.rules, mode)
    }

    #[must_use]
    pub const fn start(rules: Rules) -> Self {
        Self {
            rules,
            used: SlotsUsed::NONE,
        }
    }
}

#[derive(serde::Deserialize)]
struct SavedCursor {
    rules: Rules,
    used: u16,
}

impl TryFrom<SavedCursor> for Cursor {
    type Error = InvalidCursor;

    fn try_from(SavedCursor { rules, used }: SavedCursor) -> Result<Self, Self::Error> {
        Self::restore(rules, used)
    }
}

impl SlotsUsed {
    fn place(&mut self, rules: Rules, mode: Placing) -> Result<Option<Placement>, PastTheReach> {
        let raw = self.0;
        let placement = match (rules.slots.next(*self), mode) {
            (Next::Free(slot), _) => Ok(Some(Placement::Slot(slot))),
            (Next::PastTheEnd(_) | Next::AtTheReach, Placing::Capped) => Ok(None),
            (Next::PastTheEnd(setting), _) => Ok(Some(Placement::Beyond(setting))),
            (Next::AtTheReach, _) => Err(PastTheReach),
        }?;
        if placement.is_some() {
            let advanced = raw.strict_add(1);
            self.0 = match mode {
                Placing::Wrapping => rules.slots.wrapped(advanced),
                Placing::Capped | Placing::Lone => advanced,
            };
        }
        Ok(placement)
    }

    pub const fn restore(rules: Rules, raw: u16) -> Result<Self, InvalidCursor> {
        if raw <= rules.slots.reach() {
            Ok(Self(raw))
        } else {
            Err(InvalidCursor { raw })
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
    pub fn has_slot(self, slot: SlotIndex) -> bool {
        (self.first..=self.last).contains(&slot)
    }
}

impl SlotsUsed {
    pub const fn begin_frame(&mut self) {
        *self = Self::NONE;
    }
}

pub fn draw(rules: Rules, used: &mut SlotsUsed, draw: Draw) -> Result<Drawn, PastTheReach> {
    let Pieces(requested) = draw.pieces();
    let placing = draw.placing();
    let placements = (0..requested)
        .map_while(|_| used.place(rules, placing).transpose())
        .collect::<Result<Vec<Placement>, PastTheReach>>()?;
    let first_unshown = (0..requested).nth(placements.len());
    Ok(Drawn {
        placements,
        unshown: Pieces(
            first_unshown
                .map(|shown| requested.strict_sub(shown))
                .unwrap_or_default(),
        ),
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
    used.begin_frame();
    hidden
}

pub const fn finish_checked(
    rules: Rules,
    used: &mut SlotsUsed,
) -> Result<Option<HiddenSlots>, InvalidCursor> {
    match SlotsUsed::restore(rules, used.count()) {
        Ok(_) => Ok(finish_frame(rules, used)),
        Err(invalid) => Err(invalid),
    }
}

pub fn finish_raw(rules: Rules, raw: &mut u16) -> Result<Option<HiddenSlots>, InvalidCursor> {
    let mut used = SlotsUsed::restore(rules, *raw)?;
    let hidden = finish_frame(rules, &mut used);
    let _ = std::mem::replace(raw, used.count());
    Ok(hidden)
}
