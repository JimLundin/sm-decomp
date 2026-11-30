use serde::{Deserialize, Serialize};
use serde_big_array::Array;
pub use types::{Family, Flip, Look, MetAs, Pair, Picture, Script};

use crate::level::{BlockKind, BombableBts, PlmChoice};
use crate::room::Area;

const AREA_TABLE: u8 = 0x80;

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct ReactionId(pub u16);

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub library: u8,
    pub number: u8,
    pub queue_limit: u16,
}

impl Sound {
    #[must_use]
    pub fn name(self) -> String {
        match (self.library, self.number) {
            (2, 0x0a) => "BlockCrumbles".to_owned(),
            (2, 0x06) => "BlockBreaksOnContact".to_owned(),
            (library, number) => format!("library {library} sound {number:02X}"),
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Becomes {
    Air,
    Block,
    StandInAcross,
    StandInDown,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternCell {
    pub offset: Pair<i16>,
    pub becomes: Becomes,
    pub look: Look,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Sound(Sound),
    Show {
        pattern: Vec<PatternCell>,
        frames: u16,
    },
    Regrow,
    End,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub name: String,
    pub family: Family,
    pub whole_look: Option<Picture>,
    pub first_wait: u16,
    pub broken: Vec<Step>,
    pub touched: Vec<Step>,
    pub revealed: Vec<Step>,
}

impl Reaction {
    #[must_use]
    pub fn script(&self, script: Script) -> &[Step] {
        match script {
            Script::Broken => &self.broken,
            Script::Revealed => &self.revealed,
            Script::Touched => &self.touched,
        }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Reaction(ReactionId),
    Scroll,
    Nothing(MetAs),
    Inert,
    Other(OtherMetAs),
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OtherMetAs {
    NoFamily,
    Crumble,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    PastTable { kind: u8, bts: u8 },
    NoReaction { kind: u8, bts: u8 },
    Cell { kind: u8, bts: u8 },
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Reactions {
    all: Vec<Reaction>,
    tables: Tables,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Tables {
    pub special: Vec<Array<Option<Mark>, 256>>,
    pub special_bombed: Vec<Array<bool, 256>>,
    pub shootable: Vec<Array<Option<Mark>, 256>>,
    pub inside: Vec<Array<bool, 256>>,
    pub bombable: Vec<Mark>,
}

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

fn by_area<T: Copy>(tables: &[Array<T, 256>], area: Area, bts: u8) -> Option<T> {
    tables.get(row(area))?.get(usize::from(bts)).copied()
}

impl Reactions {
    #[must_use]
    pub const fn new(all: Vec<Reaction>, tables: Tables) -> Self {
        Self { all, tables }
    }

    #[must_use]
    pub fn all(&self) -> &[Reaction] {
        &self.all
    }

    #[must_use]
    pub fn get(&self, id: ReactionId) -> Option<&Reaction> {
        self.all.get(usize::from(id.0))
    }

    #[must_use]
    pub fn named(&self, name: &str) -> Option<ReactionId> {
        self.all
            .iter()
            .position(|reaction| reaction.name == name)
            .and_then(|index| u16::try_from(index).ok())
            .map(ReactionId)
    }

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

    #[must_use]
    pub fn holds_place_inside(&self, kind: BlockKind, area: Area) -> bool {
        let bts = kind.bts();
        matches!(kind, BlockKind::SpecialAir(_))
            && bts & AREA_TABLE != 0
            && by_area(&self.tables.inside, area, bts).unwrap_or(false)
    }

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
                        self.get(id).ok_or(refused)?.name.clone(),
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

    #[must_use]
    pub const fn class(family: Family) -> (u8, u8) {
        match family {
            Family::Crumble | Family::Speed => (0xb, 0x3),
            Family::PowerBomb | Family::Shot | Family::SuperMissile => (0xc, 0x4),
            Family::Bomb => (0xf, 0x7),
        }
    }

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
