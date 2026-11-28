//! A frame's drawing: its start, each draw in the order the frame makes them, and its end.

use types::sprite_budget::{Draw, Pieces, SlotsUsed};

use crate::table::{Next, Placement, Rules, SlotIndex};

/// What one draw gives: its pieces' placements in their order, then the count of its last
/// pieces placed nowhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// Where each placed piece goes, in piece order.
    pub placements: Vec<Placement>,
    /// Spec: `CappedDrawStopsWhenFull`. The draw's last pieces that found no room.
    pub unshown: Pieces,
}

impl Drawn {
    /// A draw that places nothing and loses nothing.
    const NOTHING: Self = Self {
        placements: Vec::new(),
        unshown: Pieces(0),
    };
}

/// Spec: `PastTheReachRefused`. The draw is refused: the table's reach is used up, so its
/// first sprite would land outside the sprite table. The slots used stay as they were.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastTheReach;

/// The slots that show nothing this frame: from `first` to the table's last slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenSlots {
    /// The first slot no draw reached.
    pub first: SlotIndex,
    /// The table's last slot.
    pub last: SlotIndex,
}

/// Spec: `FrameBeginsEmpty`. A frame begins with every slot free, whatever the last frame used.
pub const fn begin_frame(used: &mut SlotsUsed) {
    *used = SlotsUsed::NONE;
}

/// Places one draw's pieces from the slots used so far, and takes the slots it fills.
///
/// # Errors
///
/// Spec: `PastTheReachRefused`. A lone sprite, or a wrapping picture of at least one piece,
/// once the table's reach is used up; the slots used stay as they were.
pub fn draw(rules: Rules, used: &mut SlotsUsed, draw: Draw) -> Result<Drawn, PastTheReach> {
    match draw {
        Draw::Wrapping(pieces) => wrapping(rules, used, pieces),
        Draw::Capped(pieces) => Ok(capped(rules, used, pieces)),
        Draw::Lone => lone(rules, used),
    }
}

/// Spec: `LeftoverSlotsShowNothing`. The frame's drawing ends: the slots no draw reached show
/// nothing (none once the table is full), and the next frame starts from the first slot.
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

/// Where a draw's first piece goes: the next free slot (`LoneSpriteTakesTheNextSlot`,
/// `WrappingDrawTakesTheNextSlots`), the size settings past a full table
/// (`PastTheEndLandsBeyond`), or nowhere, refused (`PastTheReachRefused`).
const fn first_placement(rules: Rules, used: SlotsUsed) -> Result<Placement, PastTheReach> {
    match rules.slots.next(used) {
        Next::Free(slot) => Ok(Placement::Slot(slot)),
        Next::PastTheEnd(setting) => Ok(Placement::Beyond(setting)),
        Next::AtTheReach => Err(PastTheReach),
    }
}

/// Spec: `LoneSpriteTakesTheNextSlot`, `PastTheEndLandsBeyond`. A lone sprite takes the next
/// slot, or lands past a full table's end, and counts one slot used either way.
fn lone(rules: Rules, used: &mut SlotsUsed) -> Result<Drawn, PastTheReach> {
    let placement = first_placement(rules, *used)?;
    *used = SlotsUsed(used.0.strict_add(1));
    Ok(Drawn {
        placements: vec![placement],
        unshown: Pieces(0),
    })
}

/// Spec: `WrappingDrawTakesTheNextSlots`, `WrappingDrawWraps`, `PastTheEndLandsBeyond`. A
/// wrapping picture's first piece goes where a lone sprite would; each later piece `i` takes
/// slot `(u + i) mod S`, and the slots used become `(u + n) mod S`. A picture of no pieces
/// places nothing and is never refused.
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

/// Spec: `CappedDrawStopsWhenFull`. A capped picture takes as many of the next slots as its
/// pieces need and the table has left; its last pieces that find none are unshown. Once the
/// table is full it places nothing.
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
