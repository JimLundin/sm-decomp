use serde::{Deserialize, Serialize};
pub use tilemap::{Family, Script};
use types::room_cell::Inside;
pub use types::{Flip, Look, MetAs, Pair, Picture};

use crate::level::{BlockKind, BombableBts, Bts, PlmChoice};
use crate::room::Area;

const AREA_TABLE: u8 = 0x80;

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct ReactionId(pub u16);

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reaction {
    pub name: String,
    pub rows: tilemap::block_program::Reaction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mark {
    Reaction(ReactionId),
    Scroll,
    Nothing(MetAs),
    Inert,
    Other(OtherMetAs),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OtherMetAs {
    NoFamily,
    Crumble,
}

impl Mark {
    const NO_FAMILY: Self = Self::Other(OtherMetAs::NoFamily);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    PastTable { kind: u8, bts: u8 },
    NoReaction { kind: u8, bts: u8 },
    Cell { kind: u8, bts: Option<u8> },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Reactions {
    all: Vec<Reaction>,
    tables: Tables,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tables {
    #[serde(with = "table_rows")]
    pub special: Vec<[Option<Mark>; 256]>,
    #[serde(with = "table_rows")]
    pub special_bombed: Vec<[OtherMetAs; 256]>,
    #[serde(with = "table_rows")]
    pub shootable: Vec<[Option<Mark>; 256]>,
    #[serde(with = "table_rows")]
    pub inside: Vec<[Inside; 256]>,
    pub bombable: Vec<Mark>,
}

mod table_rows {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use serde_big_array::Array;

    pub(crate) fn serialize<T: Copy + Serialize, S: Serializer>(
        rows: &[[T; 256]],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(rows.iter().copied().map(Array))
    }

    pub(crate) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<[T; 256]>, D::Error> {
        Vec::<Array<T, 256>>::deserialize(deserializer)
            .map(|rows| rows.into_iter().map(|Array(row)| row).collect())
    }
}

const fn is_past_table(kind: u8, bts: u8) -> bool {
    matches!(
        (kind, bts),
        (0x3 | 0xb | 0x4 | 0xc, 0x50..=0x7f)
            | (0x3, 0x90..=0xff)
            | (0xb, 0x1a..=0x1d)
            | (0xb | 0xc, 0x88..=0xff)
            | (0x7 | 0xf, 0x10..=0x7f)
    )
}

fn by_area<T: Copy>(tables: &[[T; 256]], area: Area, bts: u8) -> Option<T> {
    let row = usize::from(u8::from(area));
    tables.get(row)?.get(usize::from(bts)).copied()
}

impl Reactions {
    #[must_use]
    pub const fn new(all: Vec<Reaction>, tables: Tables) -> Self {
        Self { all, tables }
    }

    pub(crate) fn has_valid_links(&self) -> bool {
        let marked_reactions = self
            .tables
            .special
            .iter()
            .chain(&self.tables.shootable)
            .flat_map(|row| row.iter().copied().flatten())
            .chain(self.tables.bombable.iter().copied());
        let names = self
            .all
            .iter()
            .map(|reaction| &reaction.name)
            .collect::<std::collections::BTreeSet<&String>>();
        names.len() == self.all.len()
            && marked_reactions
                .into_iter()
                .all(|mark| !matches!(mark, Mark::Reaction(id) if self.get(id).is_none()))
    }

    #[must_use]
    pub fn all(&self) -> &[Reaction] {
        &self.all
    }

    #[must_use]
    pub fn get(&self, ReactionId(id): ReactionId) -> Option<&Reaction> {
        self.all.get(usize::from(id))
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
        let Some(bts) = kind.cartridge_bts() else {
            return Ok(None);
        };
        let nybble = kind.nybble();
        if is_past_table(nybble, bts) {
            Err(Refused::PastTable { kind: nybble, bts })
        } else {
            self.linked_mark(self.nominal_mark(kind, area, bts), nybble, bts)
        }
    }

    fn linked_mark(
        &self,
        mark: Option<Mark>,
        nybble: u8,
        bts: u8,
    ) -> Result<Option<Mark>, Refused> {
        match mark {
            Some(Mark::Reaction(id)) => self
                .get(id)
                .map(|_| mark)
                .ok_or(Refused::NoReaction { kind: nybble, bts }),
            Some(Mark::Scroll | Mark::Nothing(_) | Mark::Inert | Mark::Other(_)) | None => Ok(mark),
        }
    }

    fn nominal_mark(&self, kind: BlockKind, area: Area, bts: u8) -> Option<Mark> {
        match kind {
            BlockKind::SpecialAir(_) | BlockKind::Special(_) => {
                Some(self.special_mark(kind, area, bts))
            }
            BlockKind::ShootableAir(PlmChoice::Common(_)) | BlockKind::Shootable(_) => Some(
                by_area(&self.tables.shootable, area, bts)
                    .flatten()
                    .unwrap_or(Mark::NO_FAMILY),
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
                    .unwrap_or(Mark::NO_FAMILY),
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
        }
    }

    fn special_mark(&self, kind: BlockKind, area: Area, bts: u8) -> Mark {
        match by_area(&self.tables.special, area, bts).flatten() {
            Some(mark) => mark,
            None => Mark::Other(self.bombed_special(kind, area, bts)),
        }
    }

    fn bombed_special(&self, kind: BlockKind, area: Area, bts: u8) -> OtherMetAs {
        let BlockKind::Special(_) = kind else {
            return OtherMetAs::NoFamily;
        };
        by_area(&self.tables.special_bombed, area, bts).unwrap_or(OtherMetAs::NoFamily)
    }

    fn inside(&self, kind: BlockKind, area: Area) -> Inside {
        let BlockKind::SpecialAir(Bts(raw)) = kind else {
            return Inside::HoldsNoPlace;
        };
        if raw & AREA_TABLE == 0 {
            Inside::HoldsNoPlace
        } else {
            by_area(&self.tables.inside, area, raw).unwrap_or(Inside::HoldsNoPlace)
        }
    }

    pub fn room_cell(
        &self,
        block: crate::level::Block,
        area: Area,
        slope: Option<types::room_cell::SlopeMark>,
    ) -> Result<types::room_cell::RoomCell, Refused> {
        use types::room_cell::{MarkMeaning, ReactingMark, ReactionName};
        let bts = block.kind.cartridge_bts();
        let refused = Refused::Cell {
            kind: block.kind.nybble(),
            bts,
        };
        let reacting = match self.mark(block.kind, area)? {
            None => None,
            Some(mark) => Some(ReactingMark {
                number: bts.ok_or(refused)?,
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
                inside: self.inside(block.kind, area),
            }),
        };
        let supplied = reacting
            .map(types::room_cell::Mark::Reacting)
            .or_else(|| slope.map(types::room_cell::Mark::Slope));
        crate::level::cell::room_cell(block, supplied).ok_or(refused)
    }

    #[must_use]
    pub const fn class(family: Family) -> (u8, u8) {
        let met = match family {
            Family::Crumble | Family::Speed => MetAs::Crumble,
            Family::PowerBomb | Family::Shot | Family::SuperMissile => MetAs::Shot,
            Family::Bomb => MetAs::Bomb,
        };
        Self::met_class(met)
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
