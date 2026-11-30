//! The blocks' reactions as the game's content gives them, in the blocks spec's format.
//!
//! The format is `docs/behaviours/world-blocks.md` §2: each reaction's family, whole look, first wait
//! and its three scripts; and what each reacting cell's mark is, by its block type, BTS and area.
//!
use serde::{Deserialize, Serialize};
pub use types::{Family, Flip, Look, MetAs, Pair, Picture, Script};

use crate::level::{BlockKind, BombableBts, PlmChoice};
use crate::room::Area;

/// The BTS bit that selects the area-specific marks.
const AREA_TABLE: u8 = 0x80;

/// A reaction, by its place in [`Reactions::all`].
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct ReactionId(pub u16);

/// A sound a script asks for: its library and number, and its queue limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    /// The sound library.
    pub library: u8,
    /// The sound's number in it.
    pub number: u8,
    /// How many sounds the queue may hold for it to be queued.
    pub queue_limit: u16,
}

impl Sound {
    /// The sound's name: the blocks' two by what they sound like, the others by their library
    /// and number.
    #[must_use]
    pub fn name(self) -> String {
        match (self.library, self.number) {
            (2, 0x0a) => "BlockCrumbles".to_owned(),
            (2, 0x06) => "BlockBreaksOnContact".to_owned(),
            (library, number) => format!("library {library} sound {number:02X}"),
        }
    }
}

/// What a pattern cell becomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Becomes {
    /// Air.
    Air,
    /// A reacting block of the family, whatever the cell was.
    Block,
    /// A stand-in along its row.
    StandInAcross,
    /// A stand-in along its column.
    StandInDown,
}

/// One cell of a show's pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternCell {
    /// Where it is from the reaction's cell.
    pub offset: Pair<i16>,
    /// What it becomes.
    pub becomes: Becomes,
    /// The look it takes.
    pub look: Look,
}

/// A script's step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Asks for a sound and goes on.
    Sound(Sound),
    /// The pattern's cells change, and the reaction waits `frames`.
    Show {
        /// The cells, in order.
        pattern: Vec<PatternCell>,
        /// The frames it waits, 1 to 32,767.
        frames: u16,
    },
    /// The cell grows back with the whole look; the reaction waits a frame.
    Regrow,
    /// The reaction ends.
    End,
}

/// A reaction: what a reacting cell does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    /// The importer's name for it.
    pub name: &'static str,
    /// Which rules start it.
    pub family: Family,
    /// The picture it has when whole, never flipped; none for the shot blocks that keep their
    /// own look.
    pub whole_look: Option<Picture>,
    /// The frames from its start to its first step.
    pub first_wait: u16,
    /// What it does when it breaks.
    pub broken: Vec<Step>,
    /// What a bomb block does when her touch breaks it; empty for the other families.
    pub touched: Vec<Step>,
    /// What a bomb that doesn't break it does; empty where it has none.
    pub revealed: Vec<Step>,
}

impl Reaction {
    /// Its script `script`.
    #[must_use]
    pub fn script(&self, script: Script) -> &[Step] {
        match script {
            Script::Broken => &self.broken,
            Script::Revealed => &self.revealed,
            Script::Touched => &self.touched,
        }
    }
}

/// A reacting cell's mark (the spec's §1), as the room's tables give it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// One of this part's reactions.
    Reaction(ReactionId),
    /// A scroll cell.
    Scroll,
    /// Reacts to nothing but holds a place, met as this family's blocks.
    Nothing(MetAs),
    /// Reacts to nothing and holds no place.
    Inert,
    /// Another part's cell, with what a blast meets it as.
    Other(OtherMetAs),
}

/// What a blast meets another part's cell as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherMetAs {
    /// No family's blocks: only its part answers it.
    NoFamily,
    /// Crumble blocks, as a station's access cells are.
    Crumble,
}

/// Why the room loader refuses a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// An asker of a cell of this type and BTS reads past its table's end, so the original's
    /// answer is a neighbouring table's word or code (LEGACY, "Reacting cells whose tables end
    /// before their mark").
    PastTable {
        /// The block type.
        kind: u8,
        /// The BTS.
        bts: u8,
    },
    /// A reacting cell of this type and BTS whose mark names a reaction this part doesn't hold.
    NoReaction {
        /// The block type.
        kind: u8,
        /// The BTS.
        bts: u8,
    },
    /// A block whose look or mark the room's cell can't hold.
    Cell {
        /// The block type.
        kind: u8,
        /// The BTS.
        bts: u8,
    },
}

/// The reactions and the reacting marks assigned by block kind and area.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reactions {
    all: Vec<Reaction>,
    tables: Tables,
}

/// Reacting marks and place rules assigned by the collision tables. The rows are in area order,
/// with the debug area last. Each row is indexed by the block's BTS.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    /// The mark for a special cell, if its touch has a reaction or holds a place.
    pub special: Vec<[Option<Mark>; 256]>,
    /// Whether a special block's blast holds a crumble place.
    pub special_bombed: Vec<[bool; 256]>,
    /// The mark for a shootable cell, if it has a reaction or holds a place.
    pub shootable: Vec<[Option<Mark>; 256]>,
    /// Whether being inside special air holds a place.
    pub inside: Vec<[bool; 256]>,
    /// The marks for the 16 assigned bombable cells, by BTS.
    pub bombable: Vec<Mark>,
}

/// The table row of `area`.
const fn row(area: Area) -> usize {
    match area {
        Area::Crateria => 0,
        Area::Brinstar => 1,
        Area::Norfair => 2,
        Area::WreckedShip => 3,
        Area::Maridia => 4,
        Area::Tourian => 5,
        Area::Ceres => 6,
        Area::Debug => 7,
    }
}

/// Whether a cell of type `kind` and BTS `bts` has an asker that reads past its table's end.
/// A special block's blast past its 16 entries reads `$B62F` at 10h..19h and 1Eh..4Fh, which the
/// importer types; at 1Ah..1Dh it reads a speed block's reveal.
fn past_table(kind: u8, bts: u8) -> bool {
    let pointers = (0x50..0x80).contains(&bts);
    match kind {
        0x3 => pointers || bts >= 0x90,
        0xb => pointers || bts >= 0x88 || (0x1a..=0x1d).contains(&bts),
        0x4 => pointers,
        0xc => pointers || bts >= 0x88,
        0x7 | 0xf => (0x10..0x80).contains(&bts),
        _ => false,
    }
}

fn by_area<T: Copy>(tables: &[[T; 256]], area: Area, bts: u8) -> Option<T> {
    tables.get(row(area))?.get(usize::from(bts)).copied()
}

impl Reactions {
    /// The reactions in id order, with the marks assigned by the room's collision tables.
    #[must_use]
    pub const fn new(all: Vec<Reaction>, tables: Tables) -> Self {
        Self { all, tables }
    }

    /// Every reaction, by its id's place.
    #[must_use]
    pub fn all(&self) -> &[Reaction] {
        &self.all
    }

    /// The reaction `id` names.
    #[must_use]
    pub fn get(&self, id: ReactionId) -> Option<&Reaction> {
        self.all.get(usize::from(id.0))
    }

    /// The reaction named `name`.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<ReactionId> {
        self.all
            .iter()
            .position(|reaction| reaction.name == name)
            .and_then(|index| u16::try_from(index).ok())
            .map(ReactionId)
    }

    /// The mark of a cell of `kind` in `area`: `None` for a kind that isn't reacting.
    ///
    /// # Errors
    ///
    /// [`Refused::PastTable`] for a cell an asker of which reads past its table's end, and
    /// [`Refused::NoReaction`] for a mark that names a reaction this part doesn't hold, which the
    /// room's loading refuses (spec §8).
    pub fn mark(&self, kind: BlockKind, area: Area) -> Result<Option<Mark>, Refused> {
        let (nybble, bts) = (kind.nybble(), kind.bts());
        if past_table(nybble, bts) {
            return Err(Refused::PastTable { kind: nybble, bts });
        }
        let mark = match kind {
            BlockKind::SpecialAir(_) | BlockKind::Special(_) => {
                let special = by_area(&self.tables.special, area, bts).flatten();
                let blast_holds_place = matches!(kind, BlockKind::Special(_))
                    && by_area(&self.tables.special_bombed, area, bts).unwrap_or(false);
                Some(special.unwrap_or(Mark::Other(if blast_holds_place {
                    OtherMetAs::Crumble
                } else {
                    OtherMetAs::NoFamily
                })))
            }
            BlockKind::ShootableAir(PlmChoice::Common(_)) | BlockKind::Shootable(_) => Some(
                by_area(&self.tables.shootable, area, bts)
                    .flatten()
                    .unwrap_or(Mark::Other(OtherMetAs::NoFamily)),
            ),
            BlockKind::ShootableAir(PlmChoice::Area(_))
            | BlockKind::BombableAir(BombableBts::Inert(_))
            | BlockKind::Bombable(BombableBts::Inert(_)) => Some(Mark::Inert),
            BlockKind::BombableAir(BombableBts::Plm(_))
            | BlockKind::Bombable(BombableBts::Plm(_)) => Some(
                self.tables
                    .bombable
                    .get(usize::from(bts))
                    .copied()
                    .unwrap_or(Mark::Other(OtherMetAs::NoFamily)),
            ),
            BlockKind::Air(_)
            | BlockKind::Slope(_)
            | BlockKind::SpikeAir(_)
            | BlockKind::HorizontalExtension(_)
            | BlockKind::UnusedAir(_)
            | BlockKind::Solid(_)
            | BlockKind::Door(_)
            | BlockKind::Spike(_)
            | BlockKind::VerticalExtension(_)
            | BlockKind::Grapple(_) => None,
        };
        match mark {
            Some(Mark::Reaction(id)) if self.get(id).is_none() => {
                Err(Refused::NoReaction { kind: nybble, bts })
            }
            Some(_) | None => Ok(mark),
        }
    }

    /// Whether she holds a place when she is inside a cell of `kind` in `area`: special air
    /// whose area's inside table names a PLM that only holds its place.
    #[must_use]
    pub fn holds_place_inside(&self, kind: BlockKind, area: Area) -> bool {
        let bts = kind.bts();
        matches!(kind, BlockKind::SpecialAir(_))
            && bts & AREA_TABLE != 0
            && by_area(&self.tables.inside, area, bts).unwrap_or(false)
    }

    /// The room cell `block` is in `area`: its kind, look and mark, a reacting kind's mark by
    /// [`Self::mark`] and [`Self::holds_place_inside`], the BTS kept as its number.
    ///
    /// # Errors
    ///
    /// What [`Self::mark`] refuses, and [`Refused::Cell`] for a block whose look or mark the
    /// room cell can't hold.
    pub fn room_cell(
        &self,
        block: crate::level::Block,
        area: Area,
    ) -> Result<types::room_cell::RoomCell, Refused> {
        use types::room_cell::{Inside, MarkMeaning, ReactingMark, ReactionName};
        let refused = Refused::Cell {
            kind: block.kind.nybble(),
            bts: block.kind.bts(),
        };
        let reacting = match self.mark(block.kind, area)? {
            None => None,
            Some(mark) => Some(ReactingMark {
                number: block.kind.bts(),
                means: match mark {
                    Mark::Reaction(id) => MarkMeaning::Reaction(ReactionName(
                        self.get(id).ok_or(refused)?.name.to_owned(),
                    )),
                    Mark::Scroll => MarkMeaning::Scroll,
                    Mark::Nothing(met_as) => MarkMeaning::Nothing(met_as),
                    Mark::Inert => MarkMeaning::Inert,
                    Mark::Other(OtherMetAs::NoFamily) => {
                        MarkMeaning::Other(types::room_cell::OtherMetAs::NoFamily)
                    }
                    Mark::Other(OtherMetAs::Crumble) => {
                        MarkMeaning::Other(types::room_cell::OtherMetAs::Crumble)
                    }
                },
                inside: if self.holds_place_inside(block.kind, area) {
                    Inside::HoldsPlace
                } else {
                    Inside::HoldsNoPlace
                },
            }),
        };
        crate::level::cell::room_cell(block, reacting).ok_or(refused)
    }

    /// The block type a cell of `family`'s reactions has as a block, and as air to her.
    #[must_use]
    pub const fn class(family: Family) -> (u8, u8) {
        match family {
            Family::Crumble | Family::Speed => (0xb, 0x3),
            Family::PowerBomb | Family::Shot | Family::SuperMissile => (0xc, 0x4),
            Family::Bomb => (0xf, 0x7),
        }
    }

    /// The block type a cell met as `met` has as a block, and as air to her.
    #[must_use]
    pub const fn met_class(met: MetAs) -> (u8, u8) {
        match met {
            MetAs::Crumble => (0xb, 0x3),
            MetAs::Shot => (0xc, 0x4),
            MetAs::Bomb => (0xf, 0x7),
        }
    }
}

#[cfg(test)]
mod tests;
