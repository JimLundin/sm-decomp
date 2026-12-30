use crate::effect_bank::EffectBank;
pub use crate::effect_bank::{CueAllowance, CueId, SoundGroup};
pub use crate::pitch::{EffectPitch, MusicalPitch};
use crate::sender::SenderCheckpoint;
pub use crate::sender::{
    CueQueue, OfferPermission, QueueError, Request, SenderProgress, SenderState, count_down,
};
use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicTurns(pub NonZeroU8);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectTurns(pub NonZeroU8);
impl MusicTurns {
    #[must_use]
    pub const fn turns(self) -> u8 {
        self.0.get()
    }
}
impl EffectTurns {
    #[must_use]
    pub const fn turns(self) -> u8 {
        self.0.get()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loudness(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimbreId(pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PitchOffset {
    Zero,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EffectVoiceId {
    V7,
    V6,
    V5,
    V4,
    V3,
    V2,
}
impl EffectVoiceId {
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::V7 => 7,
            Self::V6 => 6,
            Self::V5 => 5,
            Self::V4 => 4,
            Self::V3 => 3,
            Self::V2 => 2,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VoiceId {
    FirstMusic,
    SecondMusic,
    Effect(EffectVoiceId),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoudnessRamp {
    pub remaining: NonZeroU8,
    pub target: u8,
    pub increment: i16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackPosition {
    Root {
        cursor: usize,
    },
    Repeated {
        phrase: usize,
        cursor: usize,
        remaining: NonZeroU8,
        continuation: usize,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Articulation {
    pub ratio: u8,
    pub strength: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicEvent {
    Timing {
        duration: MusicTurns,
        articulation: Option<Articulation>,
    },
    Tone(MusicalPitch),
    Sustain,
    Loudness(u8),
    Ramp {
        turns: NonZeroU8,
        target: u8,
    },
    MasterLoudness(u8),
    Timbre(TimbreId),
    Offset(PitchOffset),
    Percussion(u16),
    EchoMix {
        voices: BTreeSet<VoiceId>,
        left: u8,
        right: u8,
    },
    EchoSpace {
        delay: u8,
        feedback: u8,
        filter: u16,
    },
    Repeat {
        phrase: usize,
        count: NonZeroU8,
    },
    Complete,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackContent {
    pub phrases: Vec<Vec<MusicEvent>>,
}
impl TrackContent {
    pub(crate) fn event_at(&self, position: TrackPosition) -> Option<&MusicEvent> {
        match position {
            TrackPosition::Root { cursor } => self.event(0, cursor),
            TrackPosition::Repeated { phrase, cursor, .. } => self.event(phrase, cursor),
        }
    }

    pub(crate) fn event(&self, phrase: usize, cursor: usize) -> Option<&MusicEvent> {
        self.phrases.get(phrase)?.get(cursor)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackState {
    pub position: TrackPosition,
    pub note: MusicTurns,
    pub release: u8,
    pub duration: MusicTurns,
    pub articulation: u8,
    pub pitch: MusicalPitch,
    pub loudness: Loudness,
    pub ramp: Option<LoudnessRamp>,
    pub timbre: TimbreId,
    pub offset: PitchOffset,
    pub strength: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EchoWrites {
    Disabled,
    Enabled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongMix {
    pub master: Loudness,
    pub percussion: u16,
    pub echo_voices: BTreeSet<VoiceId>,
    pub echo_left: u16,
    pub echo_right: u16,
    pub echo_delay: u8,
    pub feedback: u8,
    pub filter: u16,
    pub echo_enabled: EchoWrites,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SongState {
    pub tracks: Vec<TrackState>,
    pub mix: SongMix,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitchMotion {
    pub speed: NonZeroU8,
    pub target: EffectPitch,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectSpan {
    pub duration: EffectTurns,
    pub pitch: EffectPitch,
    pub timbre: TimbreId,
    pub motion: Option<PitchMotion>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectPartContent {
    pub spans: Vec<EffectSpan>,
    pub loop_start: Option<usize>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectClip {
    pub parts: Vec<EffectPartContent>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReleaseMemory {
    Inactive,
    Active(NonZeroU8),
}
impl ReleaseMemory {
    #[must_use]
    pub const fn remaining(self) -> u8 {
        match self {
            Self::Inactive => 0,
            Self::Active(count) => count.get(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LivePart {
    pub voice: EffectVoiceId,
    pub cursor: usize,
    pub instruction: u8,
    pub pitch: EffectPitch,
    pub fraction: u8,
    pub motion: Option<PitchMotion>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartState {
    Live(LivePart),
    Finished,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Playback {
    Empty,
    Prepared { cue: CueId },
    Active { cue: CueId, parts: Vec<PartState> },
}
impl Playback {
    #[must_use]
    pub const fn active_cue(&self) -> Option<CueId> {
        match self {
            &Self::Active { cue, .. } => Some(cue),
            Self::Empty | Self::Prepared { .. } => None,
        }
    }

    #[must_use]
    pub fn owned_voices(&self) -> BTreeSet<EffectVoiceId> {
        let Self::Active { parts, .. } = self else {
            return BTreeSet::new();
        };
        parts
            .iter()
            .filter_map(|part| match part {
                PartState::Live(live) => Some(live.voice),
                PartState::Finished => None,
            })
            .collect()
    }
}
pub type ReleaseHistory = Vec<ReleaseMemory>;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupState {
    pub history: ReleaseHistory,
    pub handled: Request,
    pub staged: Request,
    pub reply: Request,
    pub playback: Playback,
}
impl GroupState {
    pub fn replace_playback(&mut self, playback: Playback) {
        self.playback = playback;
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResidentMusicReply {
    pub identity: String,
    pub original_byte: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub sender: SenderCheckpoint,
    pub groups: EnumMap<SoundGroup, GroupState>,
    pub song: SongState,
    pub music_reply: ResidentMusicReply,
    pub resident_music_reply: ResidentMusicReply,
    pub reservations: BTreeSet<EffectVoiceId>,
}
impl State {
    pub fn commit(&mut self, next: Self) {
        *self = next;
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub effect_bank: EffectBank,
    pub effects: BTreeMap<CueId, EffectClip>,
    pub tracks: Vec<TrackContent>,
}
