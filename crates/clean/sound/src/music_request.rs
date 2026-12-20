use std::borrow::Cow;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, VecDeque};
use std::fmt;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

use crate::sender::DemoPlayback;

const USUAL_PASSES: u16 = 8;
const LONGEST_PASSES: u16 = 32_768;
const EFFECT_HOLD_PASSES: u16 = 8;
const CAPACITY: u16 = 8;
const PLACES_BEFORE_THE_EIGHTH: u16 = 7;
const LAST_PLACE_IN_A_SET: u16 = u16::MAX;

bounded_quantity! {
    pub struct MusicPasses(Bounded<NonZeroU16, USUAL_PASSES, LONGEST_PASSES>) as u16;
}

impl MusicPasses {
    pub const MINIMUM: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn of<const PASSES: u16>() -> Self {
        Self(Bounded::constant::<PASSES>())
    }
}

bounded_quantity! {
    pub struct MusicPassesLeft(Bounded<NonZeroU16, 1, LONGEST_PASSES>) as u16;
}

impl From<MusicPasses> for MusicPassesLeft {
    fn from(passes: MusicPasses) -> Self {
        Self(passes.0.widened())
    }
}

impl MusicPassesLeft {
    #[must_use]
    pub const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

bounded_quantity! {
    pub struct MusicEffectHold(Bounded<u8, 0, EFFECT_HOLD_PASSES>) as u8;
}

impl MusicEffectHold {
    pub const NONE: Self = Self(Bounded::LOWEST);
    pub const FULL: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn less_one(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

bounded_quantity! {
    pub struct MusicPlace(Bounded<NonZeroU16, 1, LAST_PLACE_IN_A_SET>) as u16;
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MusicSet(Cow<'static, str>);

impl MusicSet {
    pub const TITLE: Self = Self::new(Cow::Borrowed("title"));
    pub const OPENING_FIRST: Self = Self::new(Cow::Borrowed("opening_first"));
    pub const OPENING_SECOND: Self = Self::new(Cow::Borrowed("opening_second"));
    pub const INTRO_PAGES: Self = Self::new(Cow::Borrowed("intro_pages"));
    pub const CERES: Self = Self::new(Cow::Borrowed("ceres"));

    #[must_use]
    pub const fn new(name: Cow<'static, str>) -> Self {
        Self(name)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MusicTrack(Cow<'static, str>);

impl MusicTrack {
    pub const OPENING_THEME: Self = Self::new(Cow::Borrowed("opening_theme"));
    pub const TITLE_THEME: Self = Self::new(Cow::Borrowed("title_theme"));
    pub const CAPTIVITY: Self = Self::new(Cow::Borrowed("captivity"));
    pub const GALAXY_AT_PEACE: Self = Self::new(Cow::Borrowed("galaxy_at_peace"));
    pub const PAGES_THEME: Self = Self::new(Cow::Borrowed("pages_theme"));
    pub const STATION_THEME: Self = Self::new(Cow::Borrowed("station_theme"));
    pub const ESCAPE: Self = Self::new(Cow::Borrowed("escape"));

    #[must_use]
    pub const fn new(name: Cow<'static, str>) -> Self {
        Self(name)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicTrackSelection {
    Shared(MusicTrack),
    Place(MusicPlace),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicChange {
    Silence,
    Track(MusicTrack),
    Set(MusicSet),
    SelectedTrack(MusicTrackSelection),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicSelection {
    Silence,
    Track(MusicTrackSelection),
    Set(MusicSet),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicAdmission {
    DropAtSeven,
    KeepAtSeven,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicOfferResult {
    Joined,
    Dropped,
    Lost,
    IgnoredInDemo,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicRequest {
    pub change: MusicChange,
    pub delay: MusicPasses,
    pub admission: MusicAdmission,
}

impl MusicRequest {
    #[must_use]
    pub const fn usual(change: MusicChange) -> Self {
        Self {
            change,
            delay: MusicPasses::MINIMUM,
            admission: MusicAdmission::DropAtSeven,
        }
    }

    #[must_use]
    pub const fn stop() -> Self {
        Self::usual(MusicChange::Silence)
    }

    #[must_use]
    pub const fn set_then_track(
        set: MusicSet,
        track: MusicTrack,
        delay: MusicPasses,
        admission: MusicAdmission,
    ) -> [Self; 2] {
        [
            Self::usual(MusicChange::Set(set)),
            Self {
                change: MusicChange::Track(track),
                delay,
                admission,
            },
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedMusicRequest {
    waiting: WaitingMusicChange,
    admission: MusicAdmission,
}

impl PreparedMusicRequest {
    #[must_use]
    pub const fn selection(&self) -> &MusicSelection {
        &self.waiting.change
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingMusicChange {
    pub change: MusicSelection,
    pub delay: MusicPasses,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MusicBankRow {
    Shared(MusicTrack),
    Local {
        set: MusicSet,
        place: MusicPlace,
        track: Option<MusicTrack>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicBankError {
    UnknownSet,
    DuplicatePlace,
    ConflictingTrackName,
}

impl fmt::Display for MusicBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownSet => "a track row names an undeclared music set",
            Self::DuplicatePlace => "a music set has two rows for the same place",
            Self::ConflictingTrackName => "a track name refers to different selections",
        })
    }
}

impl std::error::Error for MusicBankError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicOfferError {
    UnknownSet,
    UnknownTrack,
}

impl fmt::Display for MusicOfferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownSet => "the music set has no entry in the bank",
            Self::UnknownTrack => "the track has no identity in the bank",
        })
    }
}

impl std::error::Error for MusicOfferError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MusicBank {
    sets: BTreeMap<MusicSet, BTreeMap<MusicPlace, Option<MusicTrack>>>,
    tracks: BTreeMap<MusicTrack, MusicTrackSelection>,
}

impl MusicBank {
    pub fn new(sets: Vec<MusicSet>, rows: Vec<MusicBankRow>) -> Result<Self, MusicBankError> {
        let mut bank = Self {
            sets: sets.into_iter().map(|set| (set, BTreeMap::new())).collect(),
            tracks: BTreeMap::new(),
        };
        for row in rows {
            bank.add(row)?;
        }
        Ok(bank)
    }

    fn add(&mut self, row: MusicBankRow) -> Result<(), MusicBankError> {
        match row {
            MusicBankRow::Shared(track) => {
                self.name_track(track.clone(), MusicTrackSelection::Shared(track))
            }
            MusicBankRow::Local { set, place, track } => self.add_local(&set, place, track),
        }
    }

    fn add_local(
        &mut self,
        set: &MusicSet,
        place: MusicPlace,
        track: Option<MusicTrack>,
    ) -> Result<(), MusicBankError> {
        let places = self.sets.get_mut(set).ok_or(MusicBankError::UnknownSet)?;
        if places.insert(place, track.clone()).is_some() {
            return Err(MusicBankError::DuplicatePlace);
        }
        if let Some(track) = track {
            self.name_track(track, MusicTrackSelection::Place(place))?;
        }
        Ok(())
    }

    fn name_track(
        &mut self,
        track: MusicTrack,
        choice: MusicTrackSelection,
    ) -> Result<(), MusicBankError> {
        match self.tracks.entry(track) {
            Entry::Occupied(entry) if *entry.get() != choice => {
                Err(MusicBankError::ConflictingTrackName)
            }
            Entry::Occupied(_) => Ok(()),
            Entry::Vacant(entry) => {
                entry.insert(choice);
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn resolve_track(&self, track: &MusicTrack) -> Option<&MusicTrackSelection> {
        self.tracks.get(track)
    }

    #[must_use]
    pub fn track_label(
        &self,
        set: Option<&MusicSet>,
        choice: &MusicTrackSelection,
    ) -> Option<&MusicTrack> {
        match choice {
            MusicTrackSelection::Shared(track) => self
                .tracks
                .get_key_value(track)
                .filter(|(_, selected)| *selected == choice)
                .map(|(name, _)| name),
            MusicTrackSelection::Place(place) => self.sets.get(set?)?.get(place)?.as_ref(),
        }
    }

    pub fn prepare(&self, offer: MusicRequest) -> Result<PreparedMusicRequest, MusicOfferError> {
        let change = match offer.change {
            MusicChange::Silence => MusicSelection::Silence,
            MusicChange::Set(set) => {
                self.validate_set(&set)?;
                MusicSelection::Set(set)
            }
            MusicChange::Track(track) => MusicSelection::Track(
                self.resolve_track(&track)
                    .ok_or(MusicOfferError::UnknownTrack)?
                    .clone(),
            ),
            MusicChange::SelectedTrack(choice) => {
                self.validate_track(&choice)?;
                MusicSelection::Track(choice)
            }
        };
        Ok(PreparedMusicRequest {
            waiting: WaitingMusicChange {
                change,
                delay: offer.delay,
            },
            admission: offer.admission,
        })
    }

    pub fn validate_state(&self, state: &MusicRequestState) -> Result<(), MusicOfferError> {
        let checkpoint = state.checkpoint();
        if let Some(set) = &checkpoint.set {
            self.validate_set(set)?;
        }
        if let MusicHeard::Track(track) = &checkpoint.track {
            self.validate_track(track)?;
        }
        if let Some(ActiveMusicChange::Counting { change, .. }) = &checkpoint.active {
            self.validate_selection(change)?;
        }
        for waiting in &checkpoint.waiting {
            self.validate_selection(&waiting.change)?;
        }
        Ok(())
    }

    fn validate_selection(&self, selection: &MusicSelection) -> Result<(), MusicOfferError> {
        match selection {
            MusicSelection::Silence => Ok(()),
            MusicSelection::Set(set) => self.validate_set(set),
            MusicSelection::Track(track) => self.validate_track(track),
        }
    }

    fn validate_set(&self, set: &MusicSet) -> Result<(), MusicOfferError> {
        if self.sets.contains_key(set) {
            Ok(())
        } else {
            Err(MusicOfferError::UnknownSet)
        }
    }

    fn validate_track(&self, choice: &MusicTrackSelection) -> Result<(), MusicOfferError> {
        match choice {
            MusicTrackSelection::Shared(track) if self.resolve_track(track) != Some(choice) => {
                Err(MusicOfferError::UnknownTrack)
            }
            MusicTrackSelection::Shared(_) | MusicTrackSelection::Place(_) => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ActiveMusicChange {
    Counting {
        change: MusicSelection,
        remaining: MusicPassesLeft,
    },
    LoadingSet,
}

bounded_quantity! {
    pub struct MusicQueueSize(Bounded<u8, 0, CAPACITY>) as u8;
}

impl MusicQueueSize {
    pub const EMPTY: Self = Self(Bounded::LOWEST);
    pub const FULL: Self = Self(Bounded::HIGHEST);

    const fn one_fewer(self) -> Self {
        Self(self.0.saturating_predecessor())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicHeard {
    Silence,
    Track(MusicTrackSelection),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicReply {
    pub waiting: MusicWaiting,
    pub set: Option<MusicSet>,
    pub track: MusicHeard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicWaiting {
    Ready,
    Pending,
}

impl MusicWaiting {
    #[must_use]
    pub const fn is_waiting(self) -> bool {
        matches!(self, Self::Pending)
    }
}

impl From<bool> for MusicWaiting {
    fn from(waiting: bool) -> Self {
        if waiting { Self::Pending } else { Self::Ready }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicEffects {
    Held,
    Unheld,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicRequestCheckpoint {
    pub waiting: VecDeque<WaitingMusicChange>,
    pub left_behind: MusicQueueSize,
    pub active: Option<ActiveMusicChange>,
    pub set: Option<MusicSet>,
    pub track: MusicHeard,
    pub hold: MusicEffectHold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicCheckpointError {
    Capacity,
    FullWaitingBeforeService,
    LoadingWithoutCurrentSet,
}

impl fmt::Display for MusicCheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Capacity => "a music queue holds at most eight changes",
            Self::FullWaitingBeforeService => "eight waiting changes require an active change",
            Self::LoadingWithoutCurrentSet => "a pending music load requires a current set",
        })
    }
}

impl std::error::Error for MusicCheckpointError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoMusicSetLoading;

impl fmt::Display for NoMusicSetLoading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no music set is loading")
    }
}

impl std::error::Error for NoMusicSetLoading {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "MusicRequestCheckpoint", into = "MusicRequestCheckpoint")]
pub struct MusicRequestState(MusicRequestCheckpoint);

impl TryFrom<MusicRequestCheckpoint> for MusicRequestState {
    type Error = MusicCheckpointError;

    fn try_from(checkpoint: MusicRequestCheckpoint) -> Result<Self, Self::Error> {
        let playable = checkpoint.playable_count();
        if playable.saturating_add(usize::from(checkpoint.left_behind.get()))
            > usize::from(CAPACITY)
        {
            return Err(MusicCheckpointError::Capacity);
        }
        if playable == usize::from(CAPACITY) && checkpoint.active.is_none() {
            return Err(MusicCheckpointError::FullWaitingBeforeService);
        }
        if matches!(checkpoint.active, Some(ActiveMusicChange::LoadingSet))
            && checkpoint.set.is_none()
        {
            return Err(MusicCheckpointError::LoadingWithoutCurrentSet);
        }
        Ok(Self(checkpoint))
    }
}

impl From<MusicRequestState> for MusicRequestCheckpoint {
    fn from(state: MusicRequestState) -> Self {
        state.0
    }
}

impl MusicRequestCheckpoint {
    fn playable_count(&self) -> usize {
        self.waiting
            .len()
            .saturating_add(usize::from(self.active.is_some()))
    }
}

impl MusicRequestState {
    pub const POWER_ON: Self = Self(MusicRequestCheckpoint {
        waiting: VecDeque::new(),
        left_behind: MusicQueueSize::EMPTY,
        active: None,
        set: None,
        track: MusicHeard::Silence,
        hold: MusicEffectHold::NONE,
    });

    #[must_use]
    pub const fn checkpoint(&self) -> &MusicRequestCheckpoint {
        &self.0
    }

    pub fn offer(&mut self, request: PreparedMusicRequest, demo: DemoPlayback) -> MusicOfferResult {
        if demo == DemoPlayback::Active {
            return MusicOfferResult::IgnoredInDemo;
        }
        let playable = self.0.playable_count();
        if playable == usize::from(CAPACITY) {
            self.lose_to_eight_waiting();
            return MusicOfferResult::Lost;
        }
        if playable == usize::from(PLACES_BEFORE_THE_EIGHTH)
            && request.admission == MusicAdmission::DropAtSeven
        {
            return MusicOfferResult::Dropped;
        }
        self.take_a_place(request.waiting);
        MusicOfferResult::Joined
    }

    #[must_use]
    pub fn reply(&self) -> MusicReply {
        MusicReply {
            waiting: (self.0.playable_count() != 0 || self.0.left_behind != MusicQueueSize::EMPTY)
                .into(),
            set: self.0.set.clone(),
            track: self.0.track.clone(),
        }
    }

    #[must_use]
    pub const fn set_loading(&self) -> Option<&MusicSet> {
        match &self.0.active {
            Some(ActiveMusicChange::LoadingSet) => self.0.set.as_ref(),
            Some(ActiveMusicChange::Counting { .. }) | None => None,
        }
    }

    pub fn service(&mut self) -> Option<MusicSelection> {
        if self.set_loading().is_some() {
            return None;
        }
        let Some(ActiveMusicChange::Counting { change, remaining }) = self.0.active.take() else {
            self.start_oldest();
            return None;
        };
        if let Some(remaining) = remaining.less_one() {
            self.0.active = Some(ActiveMusicChange::Counting { change, remaining });
            return None;
        }
        self.select(&change);
        Some(change)
    }

    pub fn complete_set_load(&mut self) -> Result<(), NoMusicSetLoading> {
        self.set_loading().ok_or(NoMusicSetLoading)?;
        self.0.active = None;
        self.0.hold = MusicEffectHold::FULL;
        Ok(())
    }

    pub const fn effect_step(&mut self) -> MusicEffects {
        if let Some(left) = self.0.hold.less_one() {
            self.0.hold = left;
            MusicEffects::Held
        } else {
            MusicEffects::Unheld
        }
    }

    fn take_a_place(&mut self, change: WaitingMusicChange) {
        self.0.left_behind = self.0.left_behind.one_fewer();
        self.0.waiting.push_back(change);
        if self.0.active.is_none() && self.0.waiting.len() == usize::from(CAPACITY) {
            self.0.waiting.clear();
            self.0.left_behind = MusicQueueSize::FULL;
        }
    }

    fn lose_to_eight_waiting(&mut self) {
        self.0.waiting.clear();
        self.0.left_behind = MusicQueueSize::FULL.one_fewer();
    }

    fn start_oldest(&mut self) {
        self.0.active = self
            .0
            .waiting
            .pop_front()
            .map(|oldest| ActiveMusicChange::Counting {
                change: oldest.change,
                remaining: MusicPassesLeft::from(oldest.delay),
            });
    }

    fn select(&mut self, change: &MusicSelection) {
        match change {
            MusicSelection::Silence => self.track_takes_effect(MusicHeard::Silence),
            MusicSelection::Track(track) => {
                self.track_takes_effect(MusicHeard::Track(track.clone()));
            }
            MusicSelection::Set(set) => self.set_takes_effect(set),
        }
    }

    fn track_takes_effect(&mut self, heard: MusicHeard) {
        self.0.track = heard;
        self.0.hold = MusicEffectHold::FULL;
        self.start_oldest();
    }

    fn set_takes_effect(&mut self, set: &MusicSet) {
        self.0.set = Some(set.clone());
        self.0.active = Some(ActiveMusicChange::LoadingSet);
    }
}
