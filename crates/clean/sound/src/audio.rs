pub use crate::pitch::{EffectPitch, MusicalPitch};
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::num::NonZeroU8;

#[must_use]
pub const fn count_down(count: NonZeroU8) -> Option<NonZeroU8> {
    NonZeroU8::new(count.get().saturating_sub(1))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicTurns(pub NonZeroU8);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectTurns(pub NonZeroU8);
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum VoiceId {
    FirstMusic,
    SecondMusic,
    Effect(EffectVoiceId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum SoundGroup {
    Action,
    Ambient,
    Contact,
}
impl SoundGroup {
    pub const IN_TURN_ORDER: [Self; 3] = [Self::Action, Self::Ambient, Self::Contact];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CueId {
    Footstep,
    Spin,
    EndSpin,
    Land,
    Beam,
    SamusSilence,
    BackgroundSilence,
    Door,
    ShaftExplosion,
}
impl CueId {
    #[must_use]
    pub const fn group(self) -> SoundGroup {
        match self {
            Self::Spin | Self::EndSpin | Self::Beam | Self::SamusSilence => SoundGroup::Action,
            Self::BackgroundSilence | Self::ShaftExplosion => SoundGroup::Ambient,
            Self::Footstep | Self::Land | Self::Door => SoundGroup::Contact,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Request {
    Absent,
    Cue(CueId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CueAllowance {
    One,
    Three,
    Six,
    Nine,
    Fifteen,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfferPermission {
    Enabled,
    Disabled,
    Demo,
    Explosion,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SenderProgress {
    Ready,
    AwaitCue(CueId),
    ClearDelay(NonZeroU8),
    AwaitClear,
    ResetDelay(NonZeroU8),
}
pub const QUEUE_CAPACITY: usize = 15;
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "VecDeque<CueId>", into = "VecDeque<CueId>")]
pub struct CueQueue(VecDeque<CueId>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueueOverfull;
impl std::fmt::Display for QueueOverfull {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a sound queue holds at most fifteen cues")
    }
}
impl TryFrom<VecDeque<CueId>> for CueQueue {
    type Error = QueueOverfull;
    fn try_from(cues: VecDeque<CueId>) -> Result<Self, Self::Error> {
        if cues.len() > QUEUE_CAPACITY {
            return Err(QueueOverfull);
        }
        Ok(Self(cues))
    }
}
impl From<CueQueue> for VecDeque<CueId> {
    fn from(queue: CueQueue) -> Self {
        queue.0
    }
}
impl CueQueue {
    #[must_use]
    pub const fn cues(&self) -> &VecDeque<CueId> {
        &self.0
    }
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn push(&mut self, cue: CueId) {
        if self.0.len() < QUEUE_CAPACITY {
            self.0.push_back(cue);
        }
    }
    pub fn pop_oldest(&mut self) -> Option<CueId> {
        self.0.pop_front()
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SenderState {
    pub queue: CueQueue,
    pub progress: SenderProgress,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoudnessRamp {
    pub remaining: NonZeroU8,
    pub target: u8,
    pub increment: i16,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
#[serde(from = "bool", into = "bool")]
pub enum EchoWrites {
    Disabled,
    Enabled,
}

impl From<bool> for EchoWrites {
    fn from(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

impl From<EchoWrites> for bool {
    fn from(writes: EchoWrites) -> Self {
        writes == EchoWrites::Enabled
    }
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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResidentMusicReply {
    pub identity: String,
    pub original_byte: u8,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub senders: EnumMap<SoundGroup, SenderState>,
    pub request_lines: EnumMap<SoundGroup, Request>,
    pub groups: EnumMap<SoundGroup, GroupState>,
    pub song: SongState,
    pub music_reply: ResidentMusicReply,
    pub resident_music_reply: ResidentMusicReply,
    pub reservations: BTreeSet<EffectVoiceId>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Content {
    pub effects: BTreeMap<CueId, EffectClip>,
    pub tracks: Vec<TrackContent>,
}
