use super::rows::RowLocation;
pub(crate) mod shaft;

use crate::replay::{data_failure, result::Outcome};
use game::state::video::OAM_SPRITES;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witnesses {
    room_video: Option<super::room_video::RoomVideoWitnesses>,
    shaft: Option<shaft::Shaft>,
    pub(super) passages: std::collections::BTreeMap<String, super::return_timing::PassageTiming>,
    front_end: Option<FrontEnd>,
    pub(super) preparation: super::arrival::Preparation,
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
    pub(crate) fn is_covering(&self, row: &str, first: u64, last: u64) -> bool {
        self.row == row && self.first <= first && first <= last && last <= self.last
    }

    pub(crate) fn contains(&self, place: RowLocation<&str>) -> bool {
        self.is_covering(place.row, place.local_cut, place.local_cut)
    }

    fn is_overlapping(&self, other: &Self) -> bool {
        self.row == other.row && self.first.max(other.first) <= self.last.min(other.last)
    }

    pub(crate) const fn is_valid(&self) -> bool {
        !self.row.is_empty() && self.first <= self.last
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrontEnd {
    opening_hud: RowWindow,
    intro_permissions: IntroPermissions,
    extra_finished: std::collections::BTreeMap<String, Vec<u64>>,
    music_load_returns: std::collections::BTreeMap<String, Vec<u64>>,
    early_work_end: std::collections::BTreeMap<String, Vec<u64>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(super) enum HudPublication {
    Held,
    Published,
}

impl HudPublication {
    pub(super) fn observation(self) -> Result<crate::replay::compare::Observation, Outcome> {
        crate::replay::compare::Observation::encoded("hud.setup-publish", &self)
    }
}

impl FrontEnd {
    fn is_valid(&self) -> bool {
        self.opening_hud.is_valid()
            && self.intro_permissions.is_valid()
            && self
                .extra_finished
                .iter()
                .chain(&self.music_load_returns)
                .chain(&self.early_work_end)
                .all(|(row, cuts)| is_valid_row(row, cuts))
    }

    pub(super) const fn intro_permissions(&self) -> &IntroPermissions {
        &self.intro_permissions
    }

    pub(crate) fn extra_finished(&self, row: &str) -> &[u64] {
        let Some(cuts) = self.extra_finished.get(row) else {
            return &[];
        };
        cuts
    }

    pub(super) fn load(&self, row: &str, cut: u64) -> flow::modes::MusicLoadTiming {
        if matches!(self.music_load_returns.get(row), Some(cuts) if cuts.binary_search(&cut).is_ok())
        {
            flow::modes::MusicLoadTiming::MayReturn
        } else {
            flow::modes::MusicLoadTiming::NoReturn
        }
    }

    pub(super) fn work_end(&self, row: &str, cut: u64) -> flow::modes::OpeningWorkTiming {
        if matches!(self.early_work_end.get(row), Some(cuts) if cuts.binary_search(&cut).is_ok()) {
            flow::modes::OpeningWorkTiming::MayEnd
        } else {
            flow::modes::OpeningWorkTiming::AtFrameEnd
        }
    }

    pub(super) fn hud_publication(&self, place: RowLocation<&str>) -> Option<HudPublication> {
        if place.row == self.opening_hud.row {
            Some(self.opening_publication(place.local_cut))
        } else {
            None
        }
    }

    const fn opening_publication(&self, cut: u64) -> HudPublication {
        if cut == self.opening_hud.first {
            HudPublication::Published
        } else {
            HudPublication::Held
        }
    }

    pub(crate) fn is_hud_visible(&self, place: RowLocation<&str>) -> bool {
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

    fn is_valid(&self) -> bool {
        let slot = usize::from(self.slot);
        !self.row.is_empty()
            && self.last().is_some()
            && slot < OAM_SPRITES
            && self
                .pieces
                .iter()
                .all(|&count| slot.saturating_add(usize::from(count)) <= OAM_SPRITES)
    }

    fn is_disjoint(&self, other: &Self) -> bool {
        self.row != other.row
            || matches!(other.last(), Some(cut) if cut < self.first)
            || matches!(self.last(), Some(cut) if cut < other.first)
    }

    fn counts(&self, first: u64, last: u64) -> Option<&[u8]> {
        let offset = |cut: u64| usize::try_from(cut.checked_sub(self.first)?).ok();
        self.pieces.get(offset(first)?..=offset(last)?)
    }

    pub(crate) fn slots(&self, cut: u64) -> Option<core::ops::Range<usize>> {
        let count = usize::from(self.counts(cut, cut)?.first().copied()?);
        let slot = usize::from(self.slot);
        Some(slot..slot.checked_add(count)?)
    }
}

impl Witnesses {
    pub(crate) fn resolve(declared: Option<Self>) -> Result<Self, &'static str> {
        declared
            .filter(Self::is_valid)
            .ok_or("missing or invalid played witnesses")
    }

    pub(crate) fn is_valid(&self) -> bool {
        matches!(self.room_video.as_ref(), Some(witnesses) if witnesses.is_valid())
            && matches!(self.shaft.as_ref(), Some(witnesses) if witnesses.is_valid())
            && matches!(self.front_end.as_ref(), Some(witnesses) if witnesses.is_valid())
            && self.preparation.is_valid()
            && !self.passages.is_empty()
            && self
                .passages
                .iter()
                .all(|(row, timing)| !row.is_empty() && timing.is_valid())
            && self.ribs.iter().all(RowWindow::is_valid)
            && self.health_tail.is_valid()
            && !self.ordinary.is_empty()
            && self.ordinary.iter().all(RowWindow::is_valid)
            && self.early_map.window.is_valid()
            && self.early_map.expected.is_valid()
            && self
                .samus_body
                .iter()
                .enumerate()
                .all(|(index, trace)| self.is_separate_trace(index, trace))
    }

    fn is_separate_trace(&self, index: usize, trace: &BodyTrace) -> bool {
        trace.is_valid()
            && self
                .samus_body
                .iter()
                .take(index)
                .all(|other| trace.is_disjoint(other))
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

fn catalogue_failure() -> Outcome {
    data_failure(None, "played witness catalogue")
}

fn parse(text: &str) -> Result<Witnesses, Outcome> {
    let index: Catalogue = toml::from_str(text).map_err(|_| catalogue_failure())?;
    if index.format == crate::replay::index::CURRENT_FORMAT {
        Witnesses::resolve(index.played_witnesses).map_err(|_| catalogue_failure())
    } else {
        Err(catalogue_failure())
    }
}

pub(crate) fn read(root: &std::path::Path) -> Result<Witnesses, Outcome> {
    let text = std::fs::read_to_string(root.join("scenarios/replay/index.toml"))
        .map_err(|_| data_failure(None, "played witness catalogue"))?;
    parse(&text)
}

#[cfg(test)]
pub(crate) fn indexed() -> Result<Witnesses, Outcome> {
    parse(crate::replay::REPLAY_INDEX_TEXT)
}

pub(crate) fn selected(case: &crate::replay::index::Case) -> Result<&Witnesses, Outcome> {
    case.played_witnesses
        .as_ref()
        .ok_or_else(|| data_failure(None, "case played witnesses"))
}

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IntroPermissions {
    row: String,
    first_eligible: u64,
    last_intro_work: u64,
    empty_holds: Vec<HeldCuts>,
    granted: Vec<Grant>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    permission: IntroPermission,
    cuts: Vec<u64>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HeldCuts {
    first: u64,
    last: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(super) enum IntroPermission {
    Hold,
    Begin,
    BeginAndRoom,
    RoomAndPublish,
    Publish,
}

impl IntroPermission {
    pub(super) const fn permissions(self) -> scenes::intro::CutPermissions {
        use scenes::intro::{
            CutPermissions,
            Offer::{Offered, Withheld},
        };
        const HOLD: CutPermissions = CutPermissions {
            scene_work_end: Withheld,
            new_work: Withheld,
            room_advance: Withheld,
            publication: Withheld,
        };
        match self {
            Self::Hold => HOLD,
            Self::Begin => CutPermissions {
                new_work: Offered,
                ..HOLD
            },
            Self::BeginAndRoom => CutPermissions {
                new_work: Offered,
                room_advance: Offered,
                ..HOLD
            },
            Self::RoomAndPublish => CutPermissions {
                room_advance: Offered,
                publication: Offered,
                ..HOLD
            },
            Self::Publish => CutPermissions {
                publication: Offered,
                ..HOLD
            },
        }
    }
}

const GROUPED: [IntroPermission; 4] = [
    IntroPermission::Begin,
    IntroPermission::BeginAndRoom,
    IntroPermission::RoomAndPublish,
    IntroPermission::Publish,
];

const fn is_hold_before(earlier: &HeldCuts, later: &HeldCuts) -> bool {
    earlier.last < later.first
}

impl IntroPermissions {
    fn is_valid(&self) -> bool {
        !self.row.is_empty()
            && self.first_eligible > 0
            && self.first_eligible <= self.last_intro_work
            && self
                .empty_holds
                .iter()
                .all(|&hold| self.is_hold_eligible(hold))
            && self.empty_holds.is_sorted_by(is_hold_before)
            && self.granted.len() == GROUPED.len()
            && GROUPED
                .into_iter()
                .all(|permission| self.is_granted_once(permission))
            && self
                .granted
                .iter()
                .all(|grant| self.is_group_eligible(&grant.cuts))
    }

    fn is_granted_once(&self, permission: IntroPermission) -> bool {
        self.granted
            .iter()
            .filter(|grant| grant.permission == permission)
            .count()
            == 1
    }

    fn is_hold_eligible(&self, HeldCuts { first, last }: HeldCuts) -> bool {
        self.is_cut_eligible(first) && self.is_cut_eligible(last) && first <= last
    }

    fn is_group_eligible(&self, cuts: &[u64]) -> bool {
        cuts.is_sorted_by(PartialOrd::lt) && cuts.iter().all(|&cut| self.is_cut_eligible(cut))
    }

    fn cuts(&self, permission: IntroPermission) -> &[u64] {
        match self
            .granted
            .iter()
            .find(|grant| grant.permission == permission)
        {
            Some(grant) => &grant.cuts,
            None => &[],
        }
    }

    fn is_cut_eligible(&self, cut: u64) -> bool {
        (self.first_eligible..=self.last_intro_work).contains(&cut)
    }

    pub(super) fn is_covering(&self, row: &str, cut: u64) -> bool {
        self.row == row && self.is_cut_eligible(cut)
    }

    pub(super) fn declarations(&self, cut: u64) -> Vec<IntroPermission> {
        let hold = if self
            .empty_holds
            .iter()
            .any(|hold| (hold.first..=hold.last).contains(&cut))
        {
            Some(IntroPermission::Hold)
        } else {
            None
        };
        hold.into_iter()
            .chain(
                GROUPED
                    .into_iter()
                    .filter(|&permission| self.cuts(permission).binary_search(&cut).is_ok()),
            )
            .collect()
    }
}

fn is_valid_row(row: &str, cuts: &[u64]) -> bool {
    !row.is_empty()
        && matches!(cuts.first(), Some(&cut) if cut > 0)
        && cuts.is_sorted_by(PartialOrd::lt)
}
