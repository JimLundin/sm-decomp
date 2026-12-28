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
const QUEUE_DROP_THRESHOLD: u16 = 7;
const MAX_MUSIC_PLACE: u16 = u16::MAX;

bounded_quantity! {
    pub struct MusicPasses(Bounded<NonZeroU16, USUAL_PASSES, LONGEST_PASSES>) as u16;
}

impl MusicPasses {
    pub const MINIMUM: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn of<const PASSES: u16>() -> Self {
        Self(Bounded::constant::<PASSES>())
    }

    const fn left(self) -> MusicPassesLeft {
        MusicPassesLeft(self.0.widened())
    }
}

bounded_quantity! {
    pub struct MusicPassesLeft(Bounded<NonZeroU16, 1, LONGEST_PASSES>) as u16;
}

impl From<MusicPasses> for MusicPassesLeft {
    fn from(passes: MusicPasses) -> Self {
        passes.left()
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
    pub struct MusicPlace(Bounded<NonZeroU16, 1, MAX_MUSIC_PLACE>) as u16;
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicSetId(MusicSet);

impl MusicSetId {
    #[must_use]
    pub const fn name(&self) -> &MusicSet {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct SharedTrackId(MusicTrack);

impl SharedTrackId {
    #[must_use]
    pub const fn name(&self) -> &MusicTrack {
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
enum SelectedTrack {
    Shared(SharedTrackId),
    Place(MusicPlace),
}

impl SelectedTrack {
    fn named(&self) -> MusicTrackSelection {
        self.clone().into_named()
    }

    fn into_named(self) -> MusicTrackSelection {
        match self {
            Self::Shared(SharedTrackId(name)) => MusicTrackSelection::Shared(name),
            Self::Place(place) => MusicTrackSelection::Place(place),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SelectedMusic {
    Silence,
    Track(SelectedTrack),
    Set(MusicSetId),
}

impl SelectedMusic {
    fn named(&self) -> MusicSelection {
        self.clone().into_named()
    }

    fn into_named(self) -> MusicSelection {
        match self {
            Self::Silence => MusicSelection::Silence,
            Self::Track(track) => MusicSelection::Track(track.into_named()),
            Self::Set(MusicSetId(name)) => MusicSelection::Set(name),
        }
    }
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
    waiting: WaitingMusicChange<SelectedMusic>,
    admission: MusicAdmission,
}

impl PreparedMusicRequest {
    #[must_use]
    pub fn selection(&self) -> MusicSelection {
        self.waiting.change.named()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitingMusicChange<Selection = MusicSelection> {
    pub change: Selection,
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
    DuplicateSet,
    DuplicatePlace,
    DuplicateTrackName,
    ConflictingTrackName,
}

impl fmt::Display for MusicBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UnknownSet => "a track row names an undeclared music set",
            Self::DuplicateSet => "a music set is declared more than once",
            Self::DuplicatePlace => "a music set has two rows for the same place",
            Self::DuplicateTrackName => "a track name is declared more than once",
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
    tracks: BTreeMap<MusicTrack, SelectedTrack>,
}

impl MusicBank {
    pub fn from_arrays<const SETS: usize, const ROWS: usize>(
        sets: [MusicSet; SETS],
        rows: [MusicBankRow; ROWS],
    ) -> Result<Self, MusicBankError> {
        Self::new(Vec::from(sets), Vec::from(rows))
    }

    pub fn new(sets: Vec<MusicSet>, rows: Vec<MusicBankRow>) -> Result<Self, MusicBankError> {
        let mut bank = Self {
            sets: BTreeMap::new(),
            tracks: BTreeMap::new(),
        };
        for set in sets {
            bank.declare(set)?;
        }
        for row in rows {
            bank.add(row)?;
        }
        Ok(bank)
    }

    fn declare(&mut self, set: MusicSet) -> Result<(), MusicBankError> {
        let Entry::Vacant(entry) = self.sets.entry(set) else {
            return Err(MusicBankError::DuplicateSet);
        };
        let _ = entry.insert(BTreeMap::new());
        Ok(())
    }

    fn add(&mut self, row: MusicBankRow) -> Result<(), MusicBankError> {
        match row {
            MusicBankRow::Shared(track) => {
                self.name_track(track.clone(), SelectedTrack::Shared(SharedTrackId(track)))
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
        let Entry::Vacant(entry) = places.entry(place) else {
            return Err(MusicBankError::DuplicatePlace);
        };
        let _ = entry.insert(track.clone());
        if let Some(selected) = track {
            self.name_track(selected, SelectedTrack::Place(place))?;
        }
        Ok(())
    }

    fn name_track(
        &mut self,
        track: MusicTrack,
        choice: SelectedTrack,
    ) -> Result<(), MusicBankError> {
        match self.tracks.entry(track) {
            Entry::Occupied(entry) => Err(if entry.get() == &choice {
                MusicBankError::DuplicateTrackName
            } else {
                MusicBankError::ConflictingTrackName
            }),
            Entry::Vacant(entry) => {
                let _ = entry.insert(choice);
                Ok(())
            }
        }
    }

    #[must_use]
    pub fn resolve_track(&self, track: &MusicTrack) -> Option<MusicTrackSelection> {
        self.tracks.get(track).map(SelectedTrack::named)
    }

    #[must_use]
    pub fn track_label(
        &self,
        set: Option<&MusicSet>,
        choice: &MusicTrackSelection,
    ) -> Option<&MusicTrack> {
        match choice {
            MusicTrackSelection::Shared(track) => self.shared_track(track).map(SharedTrackId::name),
            MusicTrackSelection::Place(place) => self.sets.get(set?)?.get(place)?.as_ref(),
        }
    }

    #[must_use]
    pub fn resolve_set(&self, name: &MusicSet) -> Option<MusicSetId> {
        self.sets
            .get_key_value(name)
            .map(|(set, _)| MusicSetId(set.clone()))
    }

    #[must_use]
    pub fn resolve_shared_track(&self, name: &MusicTrack) -> Option<SharedTrackId> {
        self.shared_track(name).cloned()
    }

    fn shared_track(&self, name: &MusicTrack) -> Option<&SharedTrackId> {
        match self.tracks.get(name)? {
            SelectedTrack::Shared(track) => Some(track),
            SelectedTrack::Place(_) => None,
        }
    }

    pub fn offer(
        &self,
        state: &mut MusicRequestState,
        request: MusicRequest,
        demo: DemoPlayback,
    ) -> Result<MusicOfferResult, MusicOfferError> {
        Ok(state.offer(self.prepare(request)?, demo))
    }

    pub fn prepare(&self, offer: MusicRequest) -> Result<PreparedMusicRequest, MusicOfferError> {
        let change = match offer.change {
            MusicChange::Silence => SelectedMusic::Silence,
            MusicChange::Set(set) => SelectedMusic::Set(self.check_set(&set)?),
            MusicChange::Track(track) => SelectedMusic::Track(
                self.tracks
                    .get(&track)
                    .ok_or(MusicOfferError::UnknownTrack)?
                    .clone(),
            ),
            MusicChange::SelectedTrack(choice) => SelectedMusic::Track(self.check_track(&choice)?),
        };
        Ok(PreparedMusicRequest {
            waiting: WaitingMusicChange {
                change,
                delay: offer.delay,
            },
            admission: offer.admission,
        })
    }

    pub fn restore(
        &self,
        checkpoint: MusicRequestCheckpoint,
    ) -> Result<MusicRequestState, MusicCheckpointError> {
        checkpoint.validate_queue()?;
        self.restore_selections(checkpoint)
            .map_err(MusicCheckpointError::Selection)
    }

    fn restore_selections(
        &self,
        checkpoint: MusicRequestCheckpoint,
    ) -> Result<MusicRequestState, MusicOfferError> {
        let set = checkpoint
            .set
            .as_ref()
            .map(|name| self.check_set(name))
            .transpose()?;
        let track = match checkpoint.track {
            MusicHeard::Silence => None,
            MusicHeard::Track(track) => Some(self.check_track(&track)?),
        };
        let active = match checkpoint.active {
            None => None,
            Some(ActiveMusicChange::LoadingSet) => Some(ActiveMusicChange::LoadingSet),
            Some(ActiveMusicChange::Counting { change, remaining }) => {
                Some(ActiveMusicChange::Counting {
                    change: self.check_selection(&change)?,
                    remaining,
                })
            }
        };
        let waiting = checkpoint
            .waiting
            .into_iter()
            .map(|waiting| self.check_waiting(waiting))
            .collect::<Result<VecDeque<WaitingMusicChange<SelectedMusic>>, MusicOfferError>>()?;
        Ok(MusicRequestState(MusicRequestCheckpoint {
            waiting,
            left_behind: checkpoint.left_behind,
            active,
            set,
            track,
            hold: checkpoint.hold,
        }))
    }

    pub fn validate_state(&self, state: &MusicRequestState) -> Result<(), MusicOfferError> {
        let MusicRequestState(inner) = state;
        if let Some(set) = &inner.set {
            self.check_selected_set(set)?;
        }
        if let Some(track) = &inner.track {
            self.check_selected_track(track)?;
        }
        if let Some(ActiveMusicChange::Counting { change, .. }) = &inner.active {
            self.check_selected_music(change)?;
        }
        for waiting in &inner.waiting {
            self.check_selected_music(&waiting.change)?;
        }
        Ok(())
    }

    fn check_selected_music(&self, selection: &SelectedMusic) -> Result<(), MusicOfferError> {
        match selection {
            SelectedMusic::Silence => Ok(()),
            SelectedMusic::Set(set) => self.check_selected_set(set),
            SelectedMusic::Track(track) => self.check_selected_track(track),
        }
    }

    fn check_selected_set(&self, set: &MusicSetId) -> Result<(), MusicOfferError> {
        if self.sets.contains_key(set.name()) {
            Ok(())
        } else {
            Err(MusicOfferError::UnknownSet)
        }
    }

    fn check_selected_track(&self, track: &SelectedTrack) -> Result<(), MusicOfferError> {
        match track {
            SelectedTrack::Shared(shared) => match self.shared_track(shared.name()) {
                Some(_) => Ok(()),
                None => Err(MusicOfferError::UnknownTrack),
            },
            SelectedTrack::Place(_) => Ok(()),
        }
    }

    fn check_waiting(
        &self,
        WaitingMusicChange { change, delay }: WaitingMusicChange,
    ) -> Result<WaitingMusicChange<SelectedMusic>, MusicOfferError> {
        Ok(WaitingMusicChange {
            change: self.check_selection(&change)?,
            delay,
        })
    }

    fn check_selection(
        &self,
        selection: &MusicSelection,
    ) -> Result<SelectedMusic, MusicOfferError> {
        match selection {
            MusicSelection::Silence => Ok(SelectedMusic::Silence),
            MusicSelection::Set(set) => Ok(SelectedMusic::Set(self.check_set(set)?)),
            MusicSelection::Track(track) => Ok(SelectedMusic::Track(self.check_track(track)?)),
        }
    }

    fn check_set(&self, set: &MusicSet) -> Result<MusicSetId, MusicOfferError> {
        self.resolve_set(set).ok_or(MusicOfferError::UnknownSet)
    }

    fn check_track(&self, choice: &MusicTrackSelection) -> Result<SelectedTrack, MusicOfferError> {
        match choice {
            MusicTrackSelection::Shared(track) => self
                .resolve_shared_track(track)
                .map(SelectedTrack::Shared)
                .ok_or(MusicOfferError::UnknownTrack),
            &MusicTrackSelection::Place(place) => Ok(SelectedTrack::Place(place)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ActiveMusicChange<Selection = MusicSelection> {
    Counting {
        change: Selection,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicEffects {
    Held,
    Unheld,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MusicRequestCheckpoint<Selection = MusicSelection, Set = MusicSet, Track = MusicHeard> {
    pub waiting: VecDeque<WaitingMusicChange<Selection>>,
    pub left_behind: MusicQueueSize,
    pub active: Option<ActiveMusicChange<Selection>>,
    pub set: Option<Set>,
    pub track: Track,
    pub hold: MusicEffectHold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicCheckpointError {
    Capacity,
    FullWaitingBeforeService,
    LoadingWithoutCurrentSet,
    Selection(MusicOfferError),
}

impl fmt::Display for MusicCheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capacity => f.write_str("a music queue holds at most eight changes"),
            Self::FullWaitingBeforeService => {
                f.write_str("eight waiting changes require an active change")
            }
            Self::LoadingWithoutCurrentSet => {
                f.write_str("a pending music load requires a current set")
            }
            Self::Selection(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for MusicCheckpointError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetLoadError {
    NotLoading,
}

impl fmt::Display for SetLoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no music set is loading")
    }
}

impl std::error::Error for SetLoadError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicRequestState(
    MusicRequestCheckpoint<SelectedMusic, MusicSetId, Option<SelectedTrack>>,
);

impl Serialize for MusicRequestState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.checkpoint().serialize(serializer)
    }
}

impl MusicRequestCheckpoint {
    pub fn validate_queue(&self) -> Result<(), MusicCheckpointError> {
        let playable = self.playable_count();
        match (playable, &self.active, &self.set) {
            (count, _, _)
                if count.saturating_add(usize::from(self.left_behind.get()))
                    > usize::from(CAPACITY) =>
            {
                Err(MusicCheckpointError::Capacity)
            }
            (count, None, _) if count == usize::from(CAPACITY) => {
                Err(MusicCheckpointError::FullWaitingBeforeService)
            }
            (_, Some(ActiveMusicChange::LoadingSet), None) => {
                Err(MusicCheckpointError::LoadingWithoutCurrentSet)
            }
            _ => Ok(()),
        }
    }
}

impl From<MusicRequestState> for MusicRequestCheckpoint {
    fn from(state: MusicRequestState) -> Self {
        state.checkpoint()
    }
}

impl<Selection, Set, Track> MusicRequestCheckpoint<Selection, Set, Track> {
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
        track: None,
        hold: MusicEffectHold::NONE,
    });

    #[must_use]
    pub fn checkpoint(&self) -> MusicRequestCheckpoint {
        let active = match &self.0.active {
            None => None,
            Some(ActiveMusicChange::LoadingSet) => Some(ActiveMusicChange::LoadingSet),
            Some(ActiveMusicChange::Counting { change, remaining }) => {
                Some(ActiveMusicChange::Counting {
                    change: change.named(),
                    remaining: remaining.to_owned(),
                })
            }
        };
        MusicRequestCheckpoint {
            waiting: self
                .0
                .waiting
                .iter()
                .map(|change| WaitingMusicChange {
                    change: change.change.named(),
                    delay: change.delay,
                })
                .collect(),
            left_behind: self.0.left_behind,
            active,
            set: self.set_name(),
            track: self.heard(),
            hold: self.0.hold,
        }
    }

    fn set_name(&self) -> Option<MusicSet> {
        self.0.set.as_ref().map(|set| set.name().clone())
    }

    fn heard(&self) -> MusicHeard {
        match &self.0.track {
            Some(track) => MusicHeard::Track(track.named()),
            None => MusicHeard::Silence,
        }
    }

    fn offer(&mut self, request: PreparedMusicRequest, demo: DemoPlayback) -> MusicOfferResult {
        match demo {
            DemoPlayback::Active => MusicOfferResult::IgnoredInDemo,
            DemoPlayback::Inactive => self.offer_outside_demo(request),
        }
    }

    fn offer_outside_demo(&mut self, request: PreparedMusicRequest) -> MusicOfferResult {
        let playable = self.0.playable_count();
        if playable == usize::from(CAPACITY) {
            self.0.discard_waiting(MusicQueueSize::FULL.one_fewer());
            MusicOfferResult::Lost
        } else {
            self.offer_with_room(request, playable)
        }
    }

    fn offer_with_room(
        &mut self,
        request: PreparedMusicRequest,
        playable: usize,
    ) -> MusicOfferResult {
        if playable == usize::from(QUEUE_DROP_THRESHOLD)
            && request.admission == MusicAdmission::DropAtSeven
        {
            MusicOfferResult::Dropped
        } else {
            self.0.take_a_place(request.waiting);
            MusicOfferResult::Joined
        }
    }

    #[must_use]
    pub fn reply(&self) -> MusicReply {
        MusicReply {
            waiting: if self.0.playable_count() != 0 || self.0.left_behind != MusicQueueSize::EMPTY
            {
                MusicWaiting::Pending
            } else {
                MusicWaiting::Ready
            },
            set: self.set_name(),
            track: self.heard(),
        }
    }

    #[must_use]
    pub const fn set_loading(&self) -> Option<&MusicSet> {
        match (&self.0.active, &self.0.set) {
            (Some(ActiveMusicChange::LoadingSet), Some(set)) => Some(set.name()),
            _ => None,
        }
    }

    pub fn service(&mut self) -> Option<MusicSelection> {
        match self.set_loading() {
            Some(_) => None,
            None => self.0.count_active(),
        }
    }

    pub fn complete_set_load(&mut self) -> Result<(), SetLoadError> {
        let _ = self.set_loading().ok_or(SetLoadError::NotLoading)?;
        self.0.finish_set_load();
        Ok(())
    }

    pub const fn effect_step(&mut self) -> MusicEffects {
        self.0.effect_step()
    }
}

impl MusicRequestCheckpoint<SelectedMusic, MusicSetId, Option<SelectedTrack>> {
    fn count_active(&mut self) -> Option<MusicSelection> {
        match self.active.take() {
            Some(ActiveMusicChange::Counting { change, remaining }) => {
                self.count_down(change, remaining)
            }
            None | Some(ActiveMusicChange::LoadingSet) => {
                self.start_oldest();
                None
            }
        }
    }

    fn count_down(
        &mut self,
        change: SelectedMusic,
        remaining: MusicPassesLeft,
    ) -> Option<MusicSelection> {
        match remaining.less_one() {
            Some(next) => {
                self.active = Some(ActiveMusicChange::Counting {
                    change,
                    remaining: next,
                });
                None
            }
            None => {
                self.select(&change);
                Some(change.into_named())
            }
        }
    }

    fn finish_set_load(&mut self) {
        self.active = None;
        self.hold = MusicEffectHold::FULL;
    }

    const fn effect_step(&mut self) -> MusicEffects {
        match self.hold.less_one() {
            Some(left) => {
                self.hold = left;
                MusicEffects::Held
            }
            None => MusicEffects::Unheld,
        }
    }

    fn take_a_place(&mut self, change: WaitingMusicChange<SelectedMusic>) {
        self.left_behind = self.left_behind.one_fewer();
        self.waiting.push_back(change);
        if self.active.is_none() && self.waiting.len() == usize::from(CAPACITY) {
            self.discard_waiting(MusicQueueSize::FULL);
        }
    }

    fn discard_waiting(&mut self, left_behind: MusicQueueSize) {
        self.waiting.clear();
        self.left_behind = left_behind;
    }

    fn start_oldest(&mut self) {
        self.active = self
            .waiting
            .pop_front()
            .map(|oldest| ActiveMusicChange::Counting {
                change: oldest.change,
                remaining: MusicPassesLeft::from(oldest.delay),
            });
    }

    fn select(&mut self, change: &SelectedMusic) {
        match change {
            SelectedMusic::Silence => self.track_takes_effect(None),
            SelectedMusic::Track(track) => self.track_takes_effect(Some(track.clone())),
            SelectedMusic::Set(set) => self.set_takes_effect(set),
        }
    }

    fn track_takes_effect(&mut self, heard: Option<SelectedTrack>) {
        self.track = heard;
        self.hold = MusicEffectHold::FULL;
        self.start_oldest();
    }

    fn set_takes_effect(&mut self, set: &MusicSetId) {
        self.set = Some(set.clone());
        self.active = Some(ActiveMusicChange::LoadingSet);
    }
}
