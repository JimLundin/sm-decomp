use std::borrow::Cow;
use std::collections::VecDeque;
use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};
use types::bounded::Bounded;
use types::bounded_quantity;

use crate::sender::DemoPlayback;

const USUAL_PASSES: u16 = 8;
const LONGEST_PASSES: u16 = 32_768;
const EFFECT_HOLD_PASSES: u16 = 8;
const PLACES: usize = 8;
const PLACES_BEFORE_THE_EIGHTH: usize = 7;
const LAST_PLACE_IN_A_SET: u16 = u16::MAX;

bounded_quantity! {
    pub struct MusicPasses(Bounded<u16, USUAL_PASSES, LONGEST_PASSES>) as u16;
}

impl MusicPasses {
    pub const USUAL: Self = Self(Bounded::LOWEST);

    #[must_use]
    pub const fn of<const PASSES: u16>() -> Self {
        Self(Bounded::constant::<PASSES>())
    }
}

bounded_quantity! {
    pub struct MusicPassesLeft(Bounded<u16, 1, LONGEST_PASSES>) as u16;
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicBankRow {
    pub set: MusicSet,
    pub track: MusicTrack,
    pub place: MusicPlace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicChange {
    Silence,
    Track(MusicTrack),
    Set(MusicSet),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicDelay {
    Usual,
    After(MusicPasses),
}

impl MusicDelay {
    #[must_use]
    pub const fn passes(self) -> MusicPasses {
        match self {
            Self::Usual => MusicPasses::USUAL,
            Self::After(passes) => passes,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicRequest {
    pub change: MusicChange,
    pub delay: MusicDelay,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicHeard {
    Silence,
    Track(MusicTrack),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicCountdown {
    NotStarted,
    Left(MusicPassesLeft),
}

impl MusicCountdown {
    fn of_oldest(waiting: &VecDeque<MusicRequest>) -> Self {
        let Some(oldest) = waiting.front() else {
            return Self::NotStarted;
        };
        Self::Left(MusicPassesLeft::from(oldest.delay.passes()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MusicReply {
    pub waiting: MusicWaiting,
    pub set: Option<MusicSet>,
    pub track: MusicHeard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicService {
    Skip,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicEffectStep {
    Skip,
    Run,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicPass {
    pub service: MusicService,
    pub effect_step: MusicEffectStep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicEffects {
    Held,
    Unheld,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MusicPassReport {
    pub selection: Option<MusicChange>,
    pub effects_held: MusicEffects,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrival {
    Dropped,
    Joins,
    Lost,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicRequestState {
    pub waiting: VecDeque<MusicRequest>,
    pub left_behind: VecDeque<MusicRequest>,
    pub countdown: MusicCountdown,
    pub set: Option<MusicSet>,
    pub track: MusicHeard,
    pub hold: MusicEffectHold,
}

impl MusicRequestState {
    pub const POWER_ON: Self = Self {
        waiting: VecDeque::new(),
        left_behind: VecDeque::new(),
        countdown: MusicCountdown::NotStarted,
        set: None,
        track: MusicHeard::Silence,
        hold: MusicEffectHold::NONE,
    };

    pub fn pass(&mut self, pass: MusicPass, work: impl FnOnce(&mut Self)) -> MusicPassReport {
        let selection = self.serve(pass);
        work(self);
        let effects_held = self.effect_step(pass);
        MusicPassReport {
            selection,
            effects_held,
        }
    }

    pub fn ask(&mut self, request: MusicRequest, demo: DemoPlayback) {
        match (demo, self.arrival(request.delay)) {
            (DemoPlayback::Active, _) | (DemoPlayback::Inactive, Arrival::Dropped) => {}
            (DemoPlayback::Inactive, Arrival::Joins) => self.take_a_place(request),
            (DemoPlayback::Inactive, Arrival::Lost) => self.lose_to_eight_waiting(),
        }
    }

    #[must_use]
    pub fn reply(&self) -> MusicReply {
        MusicReply {
            waiting: (!(self.waiting.is_empty() && self.left_behind.is_empty())).into(),
            set: self.set.clone(),
            track: self.track.clone(),
        }
    }

    fn arrival(&self, delay: MusicDelay) -> Arrival {
        let waiting = self.waiting.len();
        if waiting >= PLACES {
            Arrival::Lost
        } else if waiting == PLACES_BEFORE_THE_EIGHTH && delay == MusicDelay::Usual {
            Arrival::Dropped
        } else {
            Arrival::Joins
        }
    }

    fn take_a_place(&mut self, request: MusicRequest) {
        self.left_behind.pop_front();
        self.waiting.push_back(request);
        if self.waiting.len() >= PLACES && self.countdown == MusicCountdown::NotStarted {
            self.left_behind.append(&mut self.waiting);
        }
    }

    fn lose_to_eight_waiting(&mut self) {
        if let Some(oldest) = self.waiting.pop_front() {
            self.left_behind.append(&mut self.waiting);
            self.waiting.push_back(oldest);
        }
    }

    fn serve(&mut self, pass: MusicPass) -> Option<MusicChange> {
        if pass.service == MusicService::Run {
            self.oldest_counts_down()
        } else {
            None
        }
    }

    fn oldest_counts_down(&mut self) -> Option<MusicChange> {
        match self.countdown {
            MusicCountdown::NotStarted => {
                self.countdown = MusicCountdown::of_oldest(&self.waiting);
                None
            }
            MusicCountdown::Left(left) => match left.less_one() {
                Some(left) => {
                    self.countdown = MusicCountdown::Left(left);
                    None
                }
                None => self.oldest_takes_effect(),
            },
        }
    }

    fn oldest_takes_effect(&mut self) -> Option<MusicChange> {
        let Some(oldest) = self.waiting.pop_front() else {
            self.countdown = MusicCountdown::NotStarted;
            return None;
        };
        self.hold = MusicEffectHold::FULL;
        match &oldest.change {
            MusicChange::Silence => self.track_takes_effect(MusicHeard::Silence),
            MusicChange::Track(track) => self.track_takes_effect(MusicHeard::Track(track.clone())),
            MusicChange::Set(set) => self.set_takes_effect(set.clone()),
        }
        Some(oldest.change)
    }

    fn track_takes_effect(&mut self, heard: MusicHeard) {
        self.track = heard;
        self.countdown = MusicCountdown::of_oldest(&self.waiting);
    }

    fn set_takes_effect(&mut self, set: MusicSet) {
        self.set = Some(set);
        self.countdown = MusicCountdown::NotStarted;
    }

    const fn effect_step(&mut self, pass: MusicPass) -> MusicEffects {
        if matches!(pass.effect_step, MusicEffectStep::Run)
            && let Some(left) = self.hold.less_one()
        {
            self.hold = left;
            MusicEffects::Held
        } else {
            MusicEffects::Unheld
        }
    }
}
