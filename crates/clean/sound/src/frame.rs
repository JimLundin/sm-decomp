use crate::admission::{Admission, Inadmissible};
use crate::audio::{Content, CueId, EffectVoiceId, ResidentMusicReply, SoundGroup, State};
use crate::effect_bank::EffectRefusal;
use crate::effects::EffectTurnError;
use crate::sender::{EffectOfferResult, EffectService, EffectServiceResult, EffectWork};
use crate::{effects, music};
use enum_map::EnumMap;
use std::collections::BTreeSet;
use types::{bounded::Bounded, bounded_quantity};

bounded_quantity! {
    pub struct TurnCount(Bounded<u8, 0, 2>) as u8;
}

impl TurnCount {
    pub const ZERO: Self = Self(Bounded::LOWEST);
    pub const ONE: Self = Self(Bounded::constant::<1>());
    pub const TWO: Self = Self(Bounded::HIGHEST);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectCadence {
    AroundService { before: TurnCount, after: TurnCount },
    AroundHeldService { before: TurnCount, after: TurnCount },
    WithoutService(TurnCount),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameCadence {
    pub effects: EffectCadence,
    pub music: TurnCount,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioFrameError {
    Offer(EffectRefusal),
    MissingClip { group: SoundGroup, cue: CueId },
    PartMismatch { group: SoundGroup, cue: CueId },
    TrackMismatch,
    InsufficientVoices { group: SoundGroup, cue: CueId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioFrameReport {
    pub offers: Vec<EffectOfferResult>,
    pub service: EffectServiceResult,
}

#[derive(Clone, Debug)]
pub struct AudioPlayback<'a> {
    content: &'a Content,
    state: State,
}

impl<'a> AudioPlayback<'a> {
    pub fn restore(
        content: &'a Content,
        admission: Admission,
        state: State,
        resident: Option<&ResidentMusicReply>,
    ) -> Result<Self, Inadmissible> {
        admission.state(&state, content, resident)?;
        Ok(Self { content, state })
    }

    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }

    #[must_use]
    pub fn into_state(self) -> State {
        self.state
    }

    pub fn play(
        &mut self,
        work: &[EffectWork],
        cadence: FrameCadence,
    ) -> Result<AudioFrameReport, AudioFrameError> {
        let mut next = self.state.clone();
        let reports = next
            .sender
            .apply_effects(&self.content.effect_bank, work)
            .map_err(AudioFrameError::Offer)?;
        let service = advance(&mut next, self.content, cadence)?;
        self.state = next;
        Ok(AudioFrameReport {
            offers: reports,
            service,
        })
    }
}

fn advance(
    state: &mut State,
    content: &Content,
    cadence: FrameCadence,
) -> Result<EffectServiceResult, AudioFrameError> {
    let service = match cadence.effects {
        EffectCadence::AroundService { before, after }
        | EffectCadence::AroundHeldService { before, after } => {
            effect_turns(state, content, before)?;
            let opportunity = if matches!(cadence.effects, EffectCadence::AroundHeldService { .. })
            {
                EffectService::Held
            } else {
                EffectService::Ordinary(EnumMap::from_fn(|group| state.groups[group].reply))
            };
            let service = state.sender.service(opportunity);
            effect_turns(state, content, after)?;
            service
        }
        EffectCadence::WithoutService(turns) => {
            effect_turns(state, content, turns)?;
            state.sender.service(EffectService::Withheld)
        }
    };
    for _ in 0..cadence.music.get() {
        music_turn(state, content)?;
    }
    Ok(service)
}
fn effect_turns(
    state: &mut State,
    content: &Content,
    turns: TurnCount,
) -> Result<(), AudioFrameError> {
    for _ in 0..turns.get() {
        effect_turn(state, content)?;
    }
    Ok(())
}
fn effect_turn(state: &mut State, content: &Content) -> Result<(), AudioFrameError> {
    for group in SoundGroup::IN_TURN_ORDER {
        let occupied = occupied_beyond(state, group);
        let audio = &mut state.groups[group];
        effects::turn(
            audio,
            &content.effects,
            &occupied,
            &mut state.song.mix.echo_voices,
        )
        .map_err(|error| match error {
            EffectTurnError::PartMismatch(cue) => AudioFrameError::PartMismatch { group, cue },
            EffectTurnError::MissingClip(cue) => AudioFrameError::MissingClip { group, cue },
            EffectTurnError::InsufficientVoices(cue) => {
                AudioFrameError::InsufficientVoices { group, cue }
            }
        })?;
        audio.reply = audio.handled;
        audio.staged = state.sender.request_lines[group];
    }
    Ok(())
}
fn occupied_beyond(state: &State, group: SoundGroup) -> BTreeSet<EffectVoiceId> {
    let others = state
        .groups
        .iter()
        .filter(|(other, _)| *other != group)
        .flat_map(|(_, audio)| audio.playback.owned_voices());
    state.reservations.iter().copied().chain(others).collect()
}
fn music_turn(state: &mut State, content: &Content) -> Result<(), AudioFrameError> {
    music::turn(&mut state.song, &content.tracks).map_err(|_| AudioFrameError::TrackMismatch)?;
    state.music_reply.clone_from(&state.resident_music_reply);
    Ok(())
}
