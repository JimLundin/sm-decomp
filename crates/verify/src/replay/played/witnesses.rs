pub(crate) mod shaft;

use crate::replay::{data_failure, result::Outcome};
use game::state::video::OAM_SPRITES;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witnesses {
    room_video: Option<super::room_video::RoomVideoWitnesses>,
    shaft: Option<shaft::Shaft>,
    front_end: Option<FrontEnd>,
    samus_body: Vec<BodyTrace>,
    pub(crate) ribs: Vec<RowWindow>,
    pub(super) health_tail: super::health::TailWitness,
    pub(super) ordinary: Vec<RowWindow>,
    pub(super) early_map: EarlyMap,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RowWindow {
    pub(crate) row: String,
    pub(crate) first: u64,
    pub(crate) last: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EarlyMap {
    pub(super) window: RowWindow,
    pub(super) expected: crate::replay::index::FixtureFile,
}

impl RowWindow {
    pub(crate) fn covers(&self, row: &str, first: u64, last: u64) -> bool {
        self.row == row && self.first <= first && first <= last && last <= self.last
    }

    pub(crate) fn contains(&self, (row, cut): (&str, u64)) -> bool {
        self.covers(row, cut, cut)
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.row == other.row && self.first.max(other.first) <= self.last.min(other.last)
    }

    pub(crate) const fn valid(&self) -> bool {
        !self.row.is_empty() && self.first <= self.last
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrontEnd {
    opening_hud: RowWindow,
    extra_finished: std::collections::BTreeMap<String, Vec<u64>>,
}

impl FrontEnd {
    fn valid(&self) -> bool {
        self.opening_hud.valid()
            && self.extra_finished.iter().all(|(row, cuts)| {
                !row.is_empty()
                    && matches!(cuts.first(), Some(&cut) if cut > 0)
                    && cuts.is_sorted_by(|first, second| first < second)
            })
    }

    pub(crate) fn extra_finished(&self, row: &str) -> &[u64] {
        let Some(cuts) = self.extra_finished.get(row) else {
            return &[];
        };
        cuts
    }

    pub(crate) fn hud_publication(&self, (row, cut): (&str, u64)) -> Option<bool> {
        if row == self.opening_hud.row {
            Some(cut == self.opening_hud.first)
        } else {
            None
        }
    }

    pub(crate) fn hud_visible(&self, place: (&str, u64)) -> bool {
        self.opening_hud.contains(place)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BodyTrace {
    row: String,
    first: u64,
    slot: u8,
    pieces: Vec<u8>,
}

impl BodyTrace {
    fn last(&self) -> Option<u64> {
        self.first
            .checked_add(u64::try_from(self.pieces.len().checked_sub(1)?).ok()?)
    }

    fn valid(&self) -> bool {
        let slot = usize::from(self.slot);
        !self.row.is_empty()
            && self.last().is_some()
            && slot < OAM_SPRITES
            && self
                .pieces
                .iter()
                .all(|&count| slot.saturating_add(usize::from(count)) <= OAM_SPRITES)
    }

    fn disjoint(&self, other: &Self) -> bool {
        self.row != other.row
            || matches!(other.last(), Some(cut) if cut < self.first)
            || matches!(self.last(), Some(cut) if cut < other.first)
    }

    fn counts(&self, first: u64, last: u64) -> Option<&[u8]> {
        let offset = |cut: u64| usize::try_from(cut.checked_sub(self.first)?).ok();
        self.pieces.get(offset(first)?..=offset(last)?)
    }

    pub(crate) fn slots(&self, cut: u64) -> Option<core::ops::Range<usize>> {
        let count = usize::from(*self.counts(cut, cut)?.first()?);
        let slot = usize::from(self.slot);
        Some(slot..slot.checked_add(count)?)
    }
}

impl Witnesses {
    pub(crate) fn resolve(declared: Option<Self>) -> Result<Self, &'static str> {
        declared
            .filter(Self::valid)
            .ok_or("missing or invalid played witnesses")
    }

    pub(crate) fn valid(&self) -> bool {
        matches!(&self.room_video, Some(witnesses) if witnesses.valid())
            && matches!(&self.shaft, Some(witnesses) if witnesses.valid())
            && matches!(&self.front_end, Some(witnesses) if witnesses.valid())
            && self.ribs.iter().all(RowWindow::valid)
            && self.health_tail.valid()
            && !self.ordinary.is_empty()
            && self.ordinary.iter().all(RowWindow::valid)
            && self.early_map.window.valid()
            && self.early_map.expected.valid()
            && self.samus_body.iter().enumerate().all(|(index, trace)| {
                trace.valid()
                    && self
                        .samus_body
                        .iter()
                        .take(index)
                        .all(|other| trace.disjoint(other))
            })
    }

    pub(crate) fn room_video(&self) -> Result<&super::room_video::RoomVideoWitnesses, Outcome> {
        self.room_video
            .as_ref()
            .ok_or_else(|| data_failure(None, "room video witnesses"))
    }

    pub(crate) fn shaft(&self) -> Result<&shaft::Shaft, Outcome> {
        self.shaft
            .as_ref()
            .ok_or_else(|| data_failure(None, "shaft witnesses"))
    }

    pub(crate) fn front_end(&self) -> Result<&FrontEnd, Outcome> {
        self.front_end
            .as_ref()
            .ok_or_else(|| data_failure(None, "front end witnesses"))
    }

    pub(crate) fn body(&self, row: &str, first: u64, last: u64) -> Option<&BodyTrace> {
        self.samus_body
            .iter()
            .find(|trace| trace.row == row && trace.counts(first, last).is_some())
    }
}

#[derive(Deserialize)]
struct Catalogue {
    format: u16,
    played_witnesses: Option<Witnesses>,
}

fn parse(text: &str) -> Result<Witnesses, Outcome> {
    let bad = || data_failure(None, "played witness catalogue");
    let index: Catalogue = toml::from_str(text).map_err(|_| bad())?;
    if index.format != crate::replay::index::CURRENT_FORMAT {
        return Err(bad());
    }
    Witnesses::resolve(index.played_witnesses).map_err(|_| bad())
}

pub(crate) fn read(root: &std::path::Path) -> Result<Witnesses, Outcome> {
    let text = std::fs::read_to_string(root.join("scenarios/replay/index.toml"))
        .map_err(|_| data_failure(None, "played witness catalogue"))?;
    parse(&text)
}

#[cfg(test)]
pub(crate) fn indexed() -> Result<Witnesses, Outcome> {
    parse(include_str!("../../../../../scenarios/replay/index.toml"))
}

pub(crate) fn selected(case: &crate::replay::index::Case) -> Result<&Witnesses, Outcome> {
    case.played_witnesses
        .as_ref()
        .ok_or_else(|| data_failure(None, "case played witnesses"))
}

#[cfg(test)]
mod tests;
