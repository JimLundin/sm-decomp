use crate::admission::Admission;
use crate::audio::{Content, CueId, EffectVoiceId, ResidentMusicReply, SoundGroup, State};
use crate::effect_bank::EffectRefusal;
use crate::effects::{AdmittedGroup, EffectTurnError};
use crate::music::AdmittedSong;
use crate::refusal::Inadmissible;
use crate::sender::SenderCheckpoint;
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum EffectCadence {
    AroundService { before: TurnCount, after: TurnCount },
    AroundHeldService { before: TurnCount, after: TurnCount },
    WithoutService(TurnCount),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct FrameCadence {
    pub effects: EffectCadence,
    pub music: TurnCount,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioFrameError {
    Offer(EffectRefusal),
    MissingClip { group: SoundGroup, cue: CueId },
    PartMismatch { group: SoundGroup, cue: CueId },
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
    state: LiveState<'a>,
}

#[derive(Clone, Debug)]
struct LiveState<'a> {
    sender: SenderCheckpoint,
    groups: EnumMap<SoundGroup, AdmittedGroup<'a>>,
    song: AdmittedSong<'a>,
    music_reply: ResidentMusicReply,
    resident_music_reply: ResidentMusicReply,
    reservations: BTreeSet<EffectVoiceId>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct AudioContent {
    graph: Content,
    admission: Admission,
    music_reply: Option<ResidentMusicReply>,
}

impl AudioContent {
    pub fn admit(
        graph: Content,
        admission: Admission,
        music_reply: Option<ResidentMusicReply>,
    ) -> Result<Self, Inadmissible> {
        admission.content(&graph)?;
        Ok(Self {
            graph,
            admission,
            music_reply,
        })
    }

    #[must_use]
    pub const fn silent(effect_bank: crate::EffectBank) -> Self {
        Self {
            graph: Content {
                effect_bank,
                effects: std::collections::BTreeMap::new(),
                tracks: Vec::new(),
            },
            admission: Admission {
                timbres: 0,
                echo_delay: 0,
            },
            music_reply: None,
        }
    }

    #[must_use]
    pub const fn graph(&self) -> &Content {
        &self.graph
    }

    pub fn validate(&self, state: &State) -> Result<(), Inadmissible> {
        Admission::resident(state, self.music_reply.as_ref())?;
        self.admission.check_saved_state(state, &self.graph)
    }

    pub fn restore(&self, state: State) -> Result<AudioPlayback<'_>, Inadmissible> {
        Admission::resident(&state, self.music_reply.as_ref())?;
        AudioPlayback::restore_checked(&self.graph, self.admission, state)
    }
}

impl<'a> AudioPlayback<'a> {
    pub fn restore(
        content: &'a Content,
        admission: Admission,
        state: State,
        resident: Option<&ResidentMusicReply>,
    ) -> Result<Self, Inadmissible> {
        Admission::resident(&state, resident)?;
        admission.content(content)?;
        Self::restore_checked(content, admission, state)
    }

    fn restore_checked(
        content: &'a Content,
        admission: Admission,
        state: State,
    ) -> Result<Self, Inadmissible> {
        let State {
            sender,
            groups,
            song,
            music_reply,
            resident_music_reply,
            reservations,
        } = state;
        let admitted_song = admission.song(song, &content.tracks)?;
        let admitted_groups = Admission::driver(&sender, groups, &reservations, content)?;
        Ok(Self {
            content,
            state: LiveState {
                sender,
                groups: admitted_groups,
                song: admitted_song,
                music_reply,
                resident_music_reply,
                reservations,
            },
        })
    }

    #[must_use]
    pub fn state(&self) -> State {
        self.state.clone().into()
    }

    #[must_use]
    pub fn into_state(self) -> State {
        self.state.into()
    }

    pub fn play(
        &mut self,
        work: &[EffectWork],
        cadence: FrameCadence,
    ) -> Result<AudioFrameReport, AudioFrameError> {
        let (next, report) = self.clone().play_once(work, cadence)?;
        *self = next;
        Ok(report)
    }

    pub fn play_once(
        mut self,
        work: &[EffectWork],
        cadence: FrameCadence,
    ) -> Result<(Self, AudioFrameReport), AudioFrameError> {
        let offers = self
            .state
            .sender
            .apply_effects(&self.content.effect_bank, work)
            .map_err(AudioFrameError::Offer)?;
        let service = advance(&mut self.state, self.content, cadence)?;
        Ok((self, AudioFrameReport { offers, service }))
    }
}

impl From<LiveState<'_>> for State {
    fn from(state: LiveState<'_>) -> Self {
        Self {
            sender: state.sender,
            groups: state.groups.map(|_, group| group.into()),
            song: state.song.into(),
            music_reply: state.music_reply,
            resident_music_reply: state.resident_music_reply,
            reservations: state.reservations,
        }
    }
}

fn advance<'a>(
    state: &mut LiveState<'a>,
    content: &'a Content,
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
        music::turn(&mut state.song);
        state.music_reply.clone_from(&state.resident_music_reply);
    }
    Ok(service)
}
fn effect_turns<'a>(
    state: &mut LiveState<'a>,
    content: &'a Content,
    turns: TurnCount,
) -> Result<(), AudioFrameError> {
    for _ in 0..turns.get() {
        effect_turn(state, content)?;
    }
    Ok(())
}
fn effect_turn<'a>(state: &mut LiveState<'a>, content: &'a Content) -> Result<(), AudioFrameError> {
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
fn occupied_beyond(state: &LiveState<'_>, group: SoundGroup) -> BTreeSet<EffectVoiceId> {
    let others = state
        .groups
        .iter()
        .filter(|(other, _)| *other != group)
        .flat_map(|(_, audio)| audio.owned_voices());
    state.reservations.iter().copied().chain(others).collect()
}
