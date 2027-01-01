use super::{
    PopulationRefusal, PopulationTurn, ScopedFrameStart, TurnInputs,
    roster::{StationActors, StationProgress},
    stage::Stage,
    supplementary::SupplementaryActors,
};
use crate::{
    bosses::ridley::outcome::CeresDefeat,
    slots::Slot,
    warning::{
        Seconds, WarningRules, WarningTurnMode, picture::WarningContent, state::WarningState,
    },
};
use enum_map::EnumMap;
use sound::MusicTrack;
use types::{Area, BossKind, Set};

static TRACKS: &[MusicTrack] = &[MusicTrack::ESCAPE, MusicTrack::STATION_THEME];

pub const REFERENCE_WARNING: &str = "ReferenceWarning";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    WhenReady,
    NextEligibleTurn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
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
pub enum CountdownInput {
    Whole(i64),
    Fractional,
}

#[derive(Clone, Copy, Default)]
pub struct Candidate<'a> {
    pub trigger: Option<&'a str>,
    pub replacement_timing: Option<&'a str>,
    pub successor: Option<&'a str>,
    pub slot: Option<u8>,
    pub music: Option<&'a str>,
    pub countdown_seconds: Option<CountdownInput>,
    pub progress_key: Option<(Area, BossKind)>,
}

pub struct Definition<'a, T> {
    pub name: &'a str,
    pub family: &'a str,
    pub immediate_successor: Option<&'a str>,
    pub content: &'a WarningContent<'a, T>,
}

pub struct Encounter<'a, T> {
    timing: Timing,
    name: &'a str,
    pub(super) content: &'a WarningContent<'a, T>,
    pub(super) warning: WarningRules,
}

pub enum Resource<'a> {
    HeadSlot,
    Track(&'a MusicTrack),
}

impl CountdownInput {
    fn checked(self) -> Result<crate::warning::CountdownStart, Refusal> {
        let Self::Whole(seconds) = self else {
            return Err(Refusal::InvalidCountdown);
        };
        u16::try_from(seconds)
            .ok()
            .and_then(Seconds::new)
            .and_then(crate::warning::CountdownStart::from_seconds)
            .ok_or(Refusal::InvalidCountdown)
    }
}

impl Candidate<'_> {
    pub fn warning_rules(self) -> Result<WarningRules, Refusal> {
        let mut rules = WarningRules::REFERENCE;
        if let Some(track) = self.music {
            rules.track = TRACKS
                .iter()
                .find(|t| t.name() == track)
                .ok_or(Refusal::UnsupportedMusic)?;
        }
        if let Some(duration) = self.countdown_seconds {
            rules.countdown = duration.checked()?;
        }
        if let Some(key) = self.progress_key {
            rules.defeat = [CeresDefeat::MainBoss, CeresDefeat::MiniBoss]
                .into_iter()
                .find(|d| (d.boss().area, d.boss().boss) == key)
                .ok_or(Refusal::UnsupportedProgressKey)?;
        }
        Ok(rules)
    }
}

fn check_art<T>(content: &WarningContent<'_, T>) -> Result<(), Refusal> {
    if content.heading.is_empty()
        || !content.can_accept(WarningState::ready())
        || !crate::warning::schedule::ordered(content.schedule)
    {
        return Err(Refusal::IncompatibleArt);
    }
    Ok(())
}

fn resolve<'a, T>(
    reference: &'a WarningContent<'a, T>,
    definitions: &[Definition<'a, T>],
    successor: &str,
) -> Result<(&'a str, &'a WarningContent<'a, T>), Refusal> {
    check_art(reference)?;
    let mut names = std::collections::BTreeMap::from([(REFERENCE_WARNING, reference)]);
    for definition in definitions {
        if names.insert(definition.name, definition.content).is_some() {
            return Err(Refusal::DuplicateDefinition);
        }
        if definition.family != "Warning" {
            return Err(Refusal::UnsupportedFamily);
        }
        if definition.immediate_successor.is_some() {
            return Err(Refusal::ImmediateCycle);
        }
        check_art(definition.content)?;
    }
    let (&name, &content) = names
        .get_key_value(successor)
        .ok_or(Refusal::MissingDefinition)?;
    Ok((name, content))
}

impl<'a, T> Encounter<'a, T> {
    /// Validate prospective choices without consulting or changing a live checkpoint.
    pub fn admit(
        candidate: Candidate<'_>,
        reference: &'a WarningContent<'a, T>,
        definitions: &[Definition<'a, T>],
        available: impl Fn(Resource<'_>) -> bool,
    ) -> Result<Self, Refusal> {
        if !matches!(candidate.trigger, None | Some("WarningReady")) {
            return Err(Refusal::UnsupportedTrigger);
        }
        let timing = match candidate.replacement_timing {
            None | Some("WhenReady") => Timing::WhenReady,
            Some("NextEligibleTurn") => Timing::NextEligibleTurn,
            _ => return Err(Refusal::UnsupportedTiming),
        };
        if matches!(candidate.slot, Some(slot) if slot != Slot::FIRST.ordinal()) {
            return Err(Refusal::UnsupportedSlot);
        }
        if !available(Resource::HeadSlot) {
            return Err(Refusal::UnavailableHeadSlot);
        }
        let warning = candidate.warning_rules()?;
        if !available(Resource::Track(warning.track())) {
            return Err(Refusal::UnavailableMusic);
        }
        let (name, content) = resolve(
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
    pub const fn timing(&self) -> Timing {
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

    fn waits(&self, actors: &StationActors) -> bool {
        self.timing == Timing::NextEligibleTurn
            && matches!(actors.ridley(), Some(ridley) if ridley.phase.is_warning_ready())
    }

    #[must_use]
    pub fn begin(&self, actors: StationActors) -> LiveEncounter<'_, T> {
        let waited = if self.waits(&actors) {
            Some(Wait::LOWEST)
        } else {
            None
        };
        LiveEncounter {
            encounter: self,
            actors,
            waited,
        }
    }

    pub fn restore(
        &self,
        SavedEncounter { actors, waited }: SavedEncounter,
    ) -> Result<LiveEncounter<'_, T>, PopulationRefusal> {
        let progress = match (self.waits(&actors), waited) {
            (true, Some(value)) => Some(
                u8::try_from(value)
                    .ok()
                    .and_then(Wait::new)
                    .ok_or(PopulationRefusal::Station)?,
            ),
            (false, None) => None,
            _ => return Err(PopulationRefusal::Station),
        };
        if matches!(actors.warning(), Some(state) if !self.content.can_accept(state)) {
            return Err(PopulationRefusal::Warning);
        }
        Ok(LiveEncounter {
            encounter: self,
            actors,
            waited: progress,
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

pub type Wait = types::bounded::Bounded<u8, 0, 1>;

/// The caller supplies the same admitted encounter when resuming.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedEncounter {
    pub actors: StationActors,
    pub waited: Option<i64>,
}

pub struct LiveEncounter<'a, T> {
    encounter: &'a Encounter<'a, T>,
    actors: StationActors,
    waited: Option<Wait>,
}

impl<T> LiveEncounter<'_, T> {
    #[must_use]
    pub const fn actors(&self) -> &StationActors {
        &self.actors
    }

    #[must_use]
    pub const fn waited(&self) -> Option<Wait> {
        self.waited
    }

    #[must_use]
    pub fn save(&self) -> SavedEncounter {
        SavedEncounter {
            actors: self.actors.clone(),
            waited: self.waited.map(|wait| i64::from(wait.get())),
        }
    }

    /// Commit the roster and the wait together after every visit succeeds.
    pub fn advance<'b>(
        &'b mut self,
        supplementary: &SupplementaryActors,
        frame: ScopedFrameStart,
        inputs: &'b TurnInputs<'b, T>,
    ) -> Result<Option<PopulationTurn<'b, T>>, PopulationRefusal> {
        if matches!(&inputs.warning, Some(visit) if visit.mode == WarningTurnMode::Held) {
            return Ok(None);
        }
        let (scheduled, replacement) = match self.waited {
            Some(Wait::LOWEST) => (self.actors.schedule_wait(), super::Replacement::Waiting),
            _ => (
                self.actors.schedule(),
                super::Replacement::Selected(self.encounter),
            ),
        };
        let turns = super::ActorTurns {
            inputs,
            replacement,
            presence: frame.start.presence,
            report: None,
        };
        let turn = super::population_turn(scheduled, *supplementary, frame, turns)?;
        self.actors = turn.frame.actors.clone();
        self.waited = match (self.waited, self.encounter.waits(&self.actors)) {
            (_, false) => None,
            (None, true) => Some(Wait::LOWEST),
            (Some(_), true) => Some(Wait::HIGHEST),
        };
        Ok(Some(turn))
    }

    pub fn leave(&mut self) {
        self.actors.leave();
        self.waited = None;
    }
}
