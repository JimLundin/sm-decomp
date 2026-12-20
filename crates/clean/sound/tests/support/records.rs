use super::*;
use serde::Deserializer;
use serde::de::IgnoredAny;

fn decode_switch<'de, D: Deserializer<'de>, T: From<bool>>(value: D) -> Result<T, D::Error> {
    bool::deserialize(value).map(T::from)
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vectors {
    pub schema: String,
    pub fixture_mix: MixFixture,
    pub sender: Vec<SenderRow>,
    pub offer: Vec<OfferRow>,
    pub phrase: Vec<PhraseRow>,
    pub ramp: Vec<RampRow>,
    pub restart: Vec<RestartRow>,
    pub progress: Vec<ProgressRow>,
    pub staged: Vec<StagedRow>,
    pub control: Vec<ControlRow>,
    pub effect: Vec<EffectRow>,
    pub inactive_ramp: Vec<InactiveRampRow>,
    pub content_admission: Vec<AdmissionRow>,
    pub resident_reply: Vec<ResidentRow>,
    pub effect_history: Vec<HistoryRow>,
    pub effect_echo: Vec<EchoRow>,
    pub frame: Vec<FrameRow>,
}
pub fn vectors() -> Vectors {
    toml::from_str(&vector_file::read("audio-transport").expect("vector file"))
        .expect("decode all supplied vectors")
}
#[derive(Clone, Copy, Deserialize)]
pub enum ProgressKind {
    Ready,
    AwaitCue,
    ClearDelay,
    AwaitClear,
    ResetDelay,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SenderRow {
    pub id: String,
    pub group: Option<SoundGroup>,
    pub state: ProgressKind,
    pub value: u8,
    pub queue: Vec<u8>,
    pub reply: u8,
    pub after_state: ProgressKind,
    pub after_value: u8,
    pub after_queue: Vec<u8>,
    pub present: i16,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferRow {
    pub id: String,
    pub group: Option<SoundGroup>,
    pub queue: Vec<u8>,
    pub cue: u8,
    pub allowance: u8,
    #[serde(deserialize_with = "decode_switch")]
    pub enabled: Sounds,
    #[serde(deserialize_with = "decode_switch")]
    pub demo: DemoPlayback,
    #[serde(deserialize_with = "decode_switch")]
    pub exploding: ExplosionSuppression,
    pub after_queue: Vec<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArticulationFixture {
    pub ratio: u8,
    pub strength: u8,
}
#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum EventFixture {
    Timing {
        duration: u8,
        articulation: Option<ArticulationFixture>,
    },
    Tone {
        pitch: u8,
    },
    Sustain,
    Loudness {
        value: u8,
    },
    Ramp {
        turns: u8,
        target: u8,
    },
    MasterLoudness {
        value: u8,
    },
    Timbre {
        identity: u16,
    },
    PitchOffset {
        fraction: i32,
    },
    Percussion {
        identity: u16,
    },
    EchoMix {
        voices: Vec<u8>,
        left: u8,
        right: u8,
    },
    EchoSpace {
        delay: u8,
        feedback: u8,
        filter: u16,
    },
    RepeatPhrase {
        phrase: usize,
        count: u8,
    },
    CompletePhrase,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackFixture {
    pub note: u8,
    pub release: u8,
    pub duration: u8,
    pub articulation: u8,
    pub pitch: u8,
    pub loudness: u16,
    pub position: PositionFixture,
    pub repeat: RepeatFixture,
    pub ramp: RampFixture,
    pub phrases: Vec<Vec<EventFixture>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositionFixture {
    pub phrase: usize,
    pub cursor: usize,
}
#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum RepeatFixture {
    Inactive,
    Active { count: u8, return_cursor: usize },
}
#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum RampFixture {
    Inactive,
    Active {
        remaining: u8,
        target: u8,
        delta: i16,
    },
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MixFixture {
    pub percussion_set: u16,
    pub master_loudness: u16,
    pub echo_voices: BTreeSet<u8>,
    pub echo_left: u16,
    pub echo_right: u16,
    pub echo_delay: u8,
    pub feedback: u8,
    pub filter_set: u16,
    pub echo_writes_enabled: EchoWrites,
    pub timbres: Vec<u16>,
    pub tone_offsets: Vec<i32>,
    pub note_strengths: Vec<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProgressRow {
    pub id: String,
    pub note: u8,
    pub gate: u8,
    pub duration: u8,
    pub ratio: u8,
    pub after_note: u8,
    pub after_gate: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhrasePosition {
    RootReturn,
    RepeatStart,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhraseRow {
    pub id: String,
    pub remaining: u8,
    pub after_remaining: u8,
    pub after_position: PhrasePosition,
    pub after_phrase: usize,
    pub after_cursor: usize,
    pub after_note: u8,
    pub after_release: u8,
    pub after_pitch: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RampRow {
    pub id: String,
    pub volume: u16,
    pub target: u8,
    pub length: u8,
    pub delta: i16,
    pub after_volume: u16,
    pub after_remaining: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RestartRow {
    pub id: String,
    pub root_completed: u8,
    pub other_note_remaining: u8,
    pub other_repeat_remaining: u8,
    pub other_ramp_remaining: u8,
    pub master_loudness: u16,
    pub after_other_repeat_remaining: u8,
    pub after_other_ramp_remaining: u8,
    pub after_master_loudness: u16,
    pub intro_first_duration: u8,
    pub intro_second_duration: u8,
    pub intro_first_ramp_length: u8,
    pub intro_first_ramp_target: u8,
    pub first_volume: u16,
    pub second_volume: u16,
    pub after_first_note: u8,
    pub after_second_note: u8,
    pub after_first_volume: u16,
    pub after_second_volume: u16,
    pub after_first_ramp_remaining: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ControlKind {
    MasterLoudness,
    Timbre,
    PitchOffset,
    Articulation,
    PercussionChoice,
    EchoMix,
    EchoSpace,
    Loudness,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlRow {
    pub id: String,
    pub kind: ControlKind,
    pub value: Option<u16>,
    pub after_value: Option<u16>,
    pub duration: Option<u8>,
    pub ratio: Option<u8>,
    pub voices: Option<Vec<u8>>,
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub after_left: Option<u16>,
    pub after_right: Option<u16>,
    pub after_enabled: Option<bool>,
    pub delay: Option<u8>,
    pub feedback: Option<u8>,
    pub filter: Option<u16>,
    pub after_delay: Option<u8>,
    pub after_feedback: Option<u8>,
    pub after_filter: Option<u16>,
    pub ramp_remaining: Option<u8>,
    pub ramp_target: Option<u8>,
    pub ramp_delta: Option<i16>,
    pub after_ramp_remaining: Option<u8>,
    pub reserved_voices: Option<Vec<u8>>,
    pub after_reserved_voices: Option<Vec<u8>>,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Decision {
    Prepare,
    Continue,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
pub enum StagedProtection {
    Interruptible,
    Protected,
}

impl From<bool> for StagedProtection {
    fn from(active: bool) -> Self {
        if active {
            Self::Protected
        } else {
            Self::Interruptible
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StagedRow {
    pub id: String,
    pub handled: String,
    pub staged: String,
    pub protected: StagedProtection,
    pub decision: Decision,
    pub after_handled: String,
    pub after_reply: String,
}
#[derive(Deserialize, PartialEq, Eq, Default)]
#[serde(from = "bool")]
pub enum FirstPart {
    #[default]
    Live,
    Finished,
}

impl From<bool> for FirstPart {
    fn from(active: bool) -> Self {
        if active { Self::Finished } else { Self::Live }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectRow {
    pub id: String,
    pub group: SoundGroup,
    pub pitch: u8,
    pub duration: u8,
    pub slide_speed: Option<u8>,
    pub slide_target: Option<u8>,
    #[serde(default)]
    pub release: Vec<u8>,
    pub turns: u16,
    pub after_pitch: Option<u8>,
    pub after_fraction: Option<u8>,
    pub after_instruction: Option<u8>,
    pub after_release: Option<u8>,
    pub prepared_remaining: Option<u8>,
    #[serde(default)]
    pub first_finished: FirstPart,
    #[serde(default)]
    pub intro_parts: usize,
    #[serde(default)]
    pub loop_parts: usize,
    pub after_span: Option<usize>,
    #[serde(default)]
    pub occupied: Vec<u8>,
    pub after_voices: Option<Vec<u8>>,
    pub after_owned: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InactiveRampRow {
    pub id: String,
    pub first_target: u8,
    pub first_delta: i16,
    pub second_target: u8,
    pub second_delta: i16,
    pub music_turns: u16,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
pub enum AdmissionExpected {
    Refused,
    Admitted,
}

impl From<bool> for AdmissionExpected {
    fn from(active: bool) -> Self {
        if active {
            Self::Admitted
        } else {
            Self::Refused
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdmissionRow {
    pub id: String,
    pub root: Vec<EventFixture>,
    #[expect(
        dead_code,
        reason = "admission reads the root phrase only; the repeated phrase documents the case"
    )]
    #[serde(default)]
    pub repeated: Vec<EventFixture>,
    pub admitted: AdmissionExpected,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidentRow {
    pub id: String,
    pub resident_identity: String,
    pub resident_reply_alias: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<MixFixture>,
    pub music_turns: u16,
    pub expected_reply_aliases: Vec<u8>,
    pub after_restarts: u64,
    pub inputs: Vec<IgnoredAny>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionFixture {
    pub speed: u8,
    pub target: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpanFixture {
    pub duration: u8,
    pub pitch: u8,
    pub timbre: u16,
    pub motion: Option<MotionFixture>,
}
#[derive(Clone, Copy, Deserialize)]
pub enum Step {
    AllocatePrior,
    Advance,
    PrepareOne,
    PrepareDoor,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryRow {
    pub id: String,
    pub initial_history: Vec<u8>,
    pub prior_parts: usize,
    pub steps: Vec<Step>,
    pub history: Vec<Vec<u8>>,
    pub owned: Vec<usize>,
    pub prior_span: SpanFixture,
    pub one_span: SpanFixture,
    pub door_spans: Vec<SpanFixture>,
    pub door_external_voice: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EchoRow {
    pub id: String,
    pub initial_echo: Vec<u8>,
    pub external_voices: Vec<u8>,
    pub parts: usize,
    pub span: SpanFixture,
    pub release_history: Vec<u8>,
    pub turns: u16,
    pub after_echo: Vec<u8>,
    pub after_voices: Vec<u8>,
    pub reselect_echo: Vec<u8>,
}
#[derive(Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
pub enum SenderService {
    Skip,
    Run,
}

impl From<bool> for SenderService {
    fn from(active: bool) -> Self {
        if active { Self::Run } else { Self::Skip }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameStep {
    #[serde(deserialize_with = "cue_list")]
    pub offers: Vec<CueId>,
    pub before: u8,
    pub service: SenderService,
    pub after: u8,
    #[serde(default)]
    pub music: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameCut {
    pub progress: String,
    #[serde(deserialize_with = "cue_list")]
    pub queue: Vec<CueId>,
    pub request: String,
    pub staged: String,
    pub reply: String,
    pub notes: Option<Vec<u8>>,
    pub music_reply: Option<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameRow {
    pub id: String,
    #[expect(
        dead_code,
        reason = "the source documents where a recorded vector came from"
    )]
    pub source: Option<String>,
    pub group: SoundGroup,
    pub progress: String,
    #[serde(deserialize_with = "cue_list")]
    pub queue: Vec<CueId>,
    pub request: String,
    pub staged: String,
    pub handled: String,
    pub reply: String,
    pub frames: Vec<FrameStep>,
    pub expect: Vec<FrameCut>,
    pub tracks: Option<Vec<TrackFixture>>,
    pub mix: Option<MixFixture>,
    pub resident_reply_alias: Option<u8>,
    pub music_reply: Option<u8>,
}
