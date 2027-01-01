use super::{
    PopulationRefusal, PopulationTurn, ScopedFrameStart, TurnInputs,
    roster::{StationActors, StationProgress},
    stage::Stage,
    supplementary::SupplementaryActors,
};
use crate::{
    bosses::ridley::outcome::{AreaBoss, CeresDefeat},
    slots::Slot,
    warning::{
        Seconds, WarningRules, WarningTurnMode, picture::WarningContent, state::WarningState,
    },
};
use enum_map::EnumMap;
use sound::MusicTrack;
use std::collections::BTreeMap;
use types::{Area, BossKind, Set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "String")]
pub enum WarningTrigger {
    WarningReady,
    Unsupported,
}
impl From<String> for WarningTrigger {
    fn from(value: String) -> Self {
        match value.as_str() {
            "WarningReady" => Self::WarningReady,
            _ => Self::Unsupported,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "String")]
pub enum WarningSuccessorFamily {
    Warning,
    Unsupported,
}
impl From<String> for WarningSuccessorFamily {
    fn from(value: String) -> Self {
        match value.as_str() {
            "Warning" => Self::Warning,
            _ => Self::Unsupported,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "String")]
pub enum WarningMusic {
    Escape,
    StationTheme,
    Unsupported,
}
impl From<String> for WarningMusic {
    fn from(value: String) -> Self {
        if value == MusicTrack::ESCAPE.name() {
            Self::Escape
        } else if value == MusicTrack::STATION_THEME.name() {
            Self::StationTheme
        } else {
            Self::Unsupported
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "String")]
pub enum WarningTimingChoice {
    WhenReady,
    NextEligibleTurn,
    Unsupported,
}
impl From<String> for WarningTimingChoice {
    fn from(value: String) -> Self {
        match value.as_str() {
            "WhenReady" => Self::WhenReady,
            "NextEligibleTurn" => Self::NextEligibleTurn,
            _ => Self::Unsupported,
        }
    }
}

const STATION_THEME: &MusicTrack = &MusicTrack::STATION_THEME;
pub const REFERENCE_WARNING: &str = "ReferenceWarning";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningTiming {
    WhenReady,
    NextEligibleTurn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum WarningRefusal {
    UnsupportedTrigger,
    UnsupportedTiming,
    MissingDefinition,
    UnsupportedFamily,
    ImmediateCycle,
    DuplicateDefinition,
    IncompatibleArt,
    UnsupportedSlot,
    UnavailableHeadSlot,
    UnsupportedMusic,
    UnavailableMusic,
    InvalidCountdown,
    UnsupportedProgressKey,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningCountdownInput {
    Whole(i64),
    Fractional,
}

#[derive(Clone, Copy, Default)]
pub struct WarningCandidate<'a> {
    pub trigger: Option<WarningTrigger>,
    pub replacement_timing: Option<WarningTimingChoice>,
    pub successor: Option<&'a str>,
    pub slot: Option<u8>,
    pub music: Option<WarningMusic>,
    pub countdown_seconds: Option<WarningCountdownInput>,
    pub progress_key: Option<AreaBoss>,
}

pub struct WarningDefinition<'a, T> {
    pub name: &'a str,
    pub family: WarningSuccessorFamily,
    pub immediate_successor: Option<&'a str>,
    pub content: &'a WarningContent<'a, T>,
}

pub struct WarningEncounter<'a, T> {
    timing: WarningTiming,
    name: &'a str,
    content: &'a WarningContent<'a, T>,
    warning: WarningRules,
}

pub enum WarningResource<'a> {
    HeadSlot,
    Track(&'a MusicTrack),
}

impl WarningCountdownInput {
    fn checked(self) -> Result<crate::warning::CountdownStart, WarningRefusal> {
        let Self::Whole(seconds) = self else {
            return Err(WarningRefusal::InvalidCountdown);
        };
        u16::try_from(seconds)
            .ok()
            .and_then(Seconds::new)
            .and_then(crate::warning::CountdownStart::from_seconds)
            .ok_or(WarningRefusal::InvalidCountdown)
    }
}

impl WarningMusic {
    const fn track(self) -> Result<&'static MusicTrack, WarningRefusal> {
        match self {
            Self::Escape => Ok(WarningRules::REFERENCE.track),
            Self::StationTheme => Ok(STATION_THEME),
            Self::Unsupported => Err(WarningRefusal::UnsupportedMusic),
        }
    }
}

impl WarningTimingChoice {
    const fn checked(self) -> Result<WarningTiming, WarningRefusal> {
        match self {
            Self::WhenReady => Ok(WarningTiming::WhenReady),
            Self::NextEligibleTurn => Ok(WarningTiming::NextEligibleTurn),
            Self::Unsupported => Err(WarningRefusal::UnsupportedTiming),
        }
    }
}

impl WarningCandidate<'_> {
    pub fn warning_rules(self) -> Result<WarningRules, WarningRefusal> {
        let reference = WarningRules::REFERENCE;
        let track = self.music.unwrap_or(WarningMusic::Escape).track()?;
        let countdown = self
            .countdown_seconds
            .map(WarningCountdownInput::checked)
            .transpose()?
            .unwrap_or(reference.countdown);
        let defeat = match self.progress_key {
            None => reference.defeat,
            Some(key) => [CeresDefeat::MainBoss, CeresDefeat::MiniBoss]
                .into_iter()
                .find(|d| d.boss() == key)
                .ok_or(WarningRefusal::UnsupportedProgressKey)?,
        };
        Ok(WarningRules {
            track,
            countdown,
            defeat,
        })
    }
}

fn check_art<T>(content: &WarningContent<'_, T>) -> Result<(), WarningRefusal> {
    if content.heading.is_empty()
        || !content.can_accept(WarningState::ready())
        || !crate::warning::schedule::is_ordered(content.schedule)
    {
        return Err(WarningRefusal::IncompatibleArt);
    }
    Ok(())
}

impl<'a, T> WarningDefinition<'a, T> {
    fn register(
        &self,
        mut names: BTreeMap<&'a str, &'a WarningContent<'a, T>>,
    ) -> Result<BTreeMap<&'a str, &'a WarningContent<'a, T>>, WarningRefusal> {
        if names.insert(self.name, self.content).is_some() {
            return Err(WarningRefusal::DuplicateDefinition);
        }
        if self.family != WarningSuccessorFamily::Warning {
            return Err(WarningRefusal::UnsupportedFamily);
        }
        if self.immediate_successor.is_some() {
            return Err(WarningRefusal::ImmediateCycle);
        }
        check_art(self.content)?;
        Ok(names)
    }
}

struct SelectedWarning<'a, T> {
    name: &'a str,
    content: &'a WarningContent<'a, T>,
}

fn resolve<'a, T>(
    reference: &'a WarningContent<'a, T>,
    definitions: &[WarningDefinition<'a, T>],
    successor: &str,
) -> Result<SelectedWarning<'a, T>, WarningRefusal> {
    check_art(reference)?;
    let initial = BTreeMap::from([(REFERENCE_WARNING, reference)]);
    let names = definitions
        .iter()
        .try_fold(initial, |names, definition| definition.register(names))?;
    let (&name, &content) = names
        .get_key_value(successor)
        .ok_or(WarningRefusal::MissingDefinition)?;
    Ok(SelectedWarning { name, content })
}

impl<'a, T> WarningEncounter<'a, T> {
    pub fn admit(
        candidate: WarningCandidate<'_>,
        reference: &'a WarningContent<'a, T>,
        definitions: &[WarningDefinition<'a, T>],
        is_available: impl Fn(WarningResource<'_>) -> bool,
    ) -> Result<Self, WarningRefusal> {
        if !matches!(candidate.trigger, None | Some(WarningTrigger::WarningReady)) {
            return Err(WarningRefusal::UnsupportedTrigger);
        }
        let timing = candidate
            .replacement_timing
            .unwrap_or(WarningTimingChoice::WhenReady)
            .checked()?;
        if matches!(candidate.slot, Some(slot) if slot != Slot::FIRST.ordinal()) {
            return Err(WarningRefusal::UnsupportedSlot);
        }
        if !is_available(WarningResource::HeadSlot) {
            return Err(WarningRefusal::UnavailableHeadSlot);
        }
        let warning = candidate.warning_rules()?;
        if !is_available(WarningResource::Track(warning.track())) {
            return Err(WarningRefusal::UnavailableMusic);
        }
        let SelectedWarning { name, content } = resolve(
            reference,
            definitions,
            candidate.successor.unwrap_or(REFERENCE_WARNING),
        )?;
        Ok(Self {
            timing,
            name,
            content,
            warning,
        })
    }

    #[must_use]
    pub const fn successor(&self) -> &str {
        self.name
    }

    #[must_use]
    pub const fn timing(&self) -> WarningTiming {
        self.timing
    }

    #[must_use]
    pub const fn rules(&self) -> WarningRules {
        self.warning
    }

    #[must_use]
    pub const fn definition(&self) -> &WarningContent<'a, T> {
        self.content
    }

    fn should_wait(&self, actors: &StationActors) -> bool {
        self.timing == WarningTiming::NextEligibleTurn
            && matches!(actors.ridley(), Some(ridley) if ridley.phase.is_warning_ready())
    }

    pub fn begin(
        &self,
        actors: StationActors,
    ) -> Result<LiveWarningEncounter<'_, T>, PopulationRefusal> {
        let waited = if self.should_wait(&actors) {
            Some(WarningWait::PENDING)
        } else {
            None
        };
        self.live(actors, waited)
    }

    fn restored_wait(
        &self,
        actors: &StationActors,
        waited: Option<i64>,
    ) -> Result<Option<WarningWait>, PopulationRefusal> {
        if self.should_wait(actors) != waited.is_some() {
            return Err(PopulationRefusal::Station);
        }
        waited.map(WarningWait::restore).transpose()
    }
    pub fn restore(
        &self,
        SavedWarningEncounter { actors, waited }: SavedWarningEncounter,
    ) -> Result<LiveWarningEncounter<'_, T>, PopulationRefusal> {
        let progress = self.restored_wait(&actors, waited)?;
        self.live(actors, progress)
    }

    fn live(
        &self,
        actors: StationActors,
        waited: Option<WarningWait>,
    ) -> Result<LiveWarningEncounter<'_, T>, PopulationRefusal> {
        if matches!(actors.warning(), Some(state) if !self.content.can_accept(state)) {
            return Err(PopulationRefusal::Warning);
        }
        Ok(LiveWarningEncounter {
            encounter: self,
            actors,
            waited,
        })
    }
}

impl WarningRules {
    #[must_use]
    pub fn progress(self, stage: Stage, marked: &EnumMap<Area, Set<BossKind>>) -> StationProgress {
        StationProgress {
            stage,
            ridley: self.defeat.outcome(marked),
        }
    }
}

types::bounded_quantity! {
    pub struct WarningWait(Bounded<u8, 0, 1>) as u8;
}

impl WarningWait {
    const PENDING: Self = Self(types::bounded::Bounded::LOWEST);
    const SPENT: Self = Self(types::bounded::Bounded::HIGHEST);
    fn restore(value: i64) -> Result<Self, PopulationRefusal> {
        u8::try_from(value)
            .ok()
            .and_then(Self::new)
            .ok_or(PopulationRefusal::Station)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedWarningEncounter {
    pub actors: StationActors,
    pub waited: Option<i64>,
}

pub struct LiveWarningEncounter<'a, T> {
    encounter: &'a WarningEncounter<'a, T>,
    actors: StationActors,
    waited: Option<WarningWait>,
}

impl<T> LiveWarningEncounter<'_, T> {
    #[must_use]
    pub const fn actors(&self) -> &StationActors {
        &self.actors
    }

    #[must_use]
    pub const fn waited(&self) -> Option<WarningWait> {
        self.waited
    }

    #[must_use]
    pub fn save(&self) -> SavedWarningEncounter {
        SavedWarningEncounter {
            actors: self.actors.clone(),
            waited: self.waited.map(|wait| i64::from(wait.get())),
        }
    }

    pub fn advance<'b>(
        &mut self,
        supplementary: &SupplementaryActors,
        frame: ScopedFrameStart,
        inputs: &TurnInputs<'b, T>,
    ) -> Result<Option<PopulationTurn<'b, T>>, PopulationRefusal>
    where
        Self: 'b,
    {
        if matches!(&inputs.warning, Some(visit) if visit.mode == WarningTurnMode::Held) {
            return Ok(None);
        }
        let replacement = match self.waited {
            Some(WarningWait::PENDING) => super::Replacement::Waiting,
            _ => super::Replacement::Selected {
                content: self.encounter.content,
                rules: self.encounter.warning,
            },
        };
        let scheduled = match replacement {
            super::Replacement::Waiting => self.actors.schedule_wait(),
            super::Replacement::Reference | super::Replacement::Selected { .. } => {
                self.actors.schedule()
            }
        };
        let turns = super::ActorTurns {
            inputs,
            replacement,
            presence: frame.start.presence,
            report: None,
        };
        let turn = turns.population_turn(scheduled, *supplementary, frame)?;
        self.actors = turn.frame.actors.clone();
        self.waited = self.next_wait();
        Ok(Some(turn))
    }

    fn next_wait(&self) -> Option<WarningWait> {
        if !self.encounter.should_wait(&self.actors) {
            return None;
        }
        Some(match self.waited {
            None => WarningWait::PENDING,
            Some(_) => WarningWait::SPENT,
        })
    }

    pub fn leave(&mut self) {
        self.actors.leave();
        self.waited = None;
    }
}
