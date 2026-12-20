use super::draws::{Draw, Pieces, SlotsUsed};

use super::table::{Next, Placement, Rules, SlotIndex};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub placements: Vec<Placement>,
    pub unshown: Pieces,
}

impl Drawn {
    const NOTHING: Self = Self {
        placements: Vec::new(),
        unshown: Pieces(0),
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastTheReach;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidCursor;

impl SlotsUsed {
    pub const fn restore(rules: Rules, raw: u16) -> Result<Self, InvalidCursor> {
        if raw <= rules.slots.reach() {
            Ok(Self(raw))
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
    match draw {
        Draw::Wrapping(pieces) => wrapping(rules, used, pieces),
        Draw::Capped(pieces) => Ok(capped(rules, used, pieces)),
        Draw::Lone => lone(rules, used),
    }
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
    match SlotsUsed::restore(rules, used.0) {
        Ok(_) => Ok(finish_frame(rules, used)),
        Err(invalid) => Err(invalid),
    }
}

const fn first_placement(rules: Rules, used: SlotsUsed) -> Result<Placement, PastTheReach> {
    match rules.slots.next(used) {
        Next::Free(slot) => Ok(Placement::Slot(slot)),
        Next::PastTheEnd(setting) => Ok(Placement::Beyond(setting)),
        Next::AtTheReach => Err(PastTheReach),
    }
}

fn lone(rules: Rules, used: &mut SlotsUsed) -> Result<Drawn, PastTheReach> {
    let placement = first_placement(rules, *used)?;
    *used = SlotsUsed(used.0.strict_add(1));
    Ok(Drawn {
        placements: vec![placement],
        unshown: Pieces(0),
    })
}

fn wrapping(rules: Rules, used: &mut SlotsUsed, pieces: Pieces) -> Result<Drawn, PastTheReach> {
    if pieces == Pieces(0) {
        return Ok(Drawn::NOTHING);
    }
    let first = first_placement(rules, *used)?;
    let from = *used;
    let later = (1..pieces.0).map(|ahead| Placement::Slot(rules.slots.wrapped(from, ahead)));
    *used = SlotsUsed(rules.slots.wrapped(from, pieces.0).get());
    Ok(Drawn {
        placements: core::iter::once(first).chain(later).collect(),
        unshown: Pieces(0),
    })
}

fn capped(rules: Rules, used: &mut SlotsUsed, pieces: Pieces) -> Drawn {
    let Next::Free(from) = rules.slots.next(*used) else {
        return Drawn {
            placements: Vec::new(),
            unshown: pieces,
        };
    };
    let room = rules.slots.slots().strict_sub(from.get());
    let shown = pieces.0.min(room);
    let to = from.get().strict_add(shown);
    *used = SlotsUsed(to);
    Drawn {
        placements: (from.get()..to)
            .map(|slot| Placement::Slot(SlotIndex(slot)))
            .collect(),
        unshown: Pieces(pieces.0.strict_sub(shown)),
    }
}
