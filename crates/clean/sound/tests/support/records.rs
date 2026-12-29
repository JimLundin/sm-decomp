use super::{
    BTreeSet, CueAllowance, CueId, CueQueue, DemoPlayback, Deserialize, EchoWrites, EffectPitch,
    EffectSpan, EffectTurns, EffectVoiceId, ExplosionSuppression, FrameCadence, MusicEvent,
    PitchMotion, ReleaseHistory, Request, SenderProgress, SongMix, SoundGroup, Sounds,
    TrackContent, TrackState, VoiceId,
};
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vectors {
    pub schema: String,
    pub fixture_mix: SongMix,
    pub sender: NonEmpty<SenderRow>,
    pub offer: NonEmpty<OfferRow>,
    pub phrase: NonEmpty<PhraseRow>,
    pub ramp: NonEmpty<RampRow>,
    pub restart: NonEmpty<RestartRow>,
    pub progress: NonEmpty<ProgressRow>,
    pub staged: NonEmpty<StagedRow>,
    pub control: NonEmpty<ControlRow>,
    pub effect: NonEmpty<EffectRow>,
    pub inactive_ramp: NonEmpty<InactiveRampRow>,
    pub content_admission: NonEmpty<AdmissionRow>,
    pub resident_reply: NonEmpty<ResidentRow>,
    pub effect_history: NonEmpty<HistoryRow>,
    pub effect_echo: NonEmpty<EchoRow>,
    pub frame: NonEmpty<FrameRow>,
}
pub(crate) fn vectors() -> Vectors {
    toml::from_str(&vector_file::read("audio-transport").expect("vector file"))
        .expect("decode all supplied vectors")
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SenderRow {
    pub id: String,
    pub group: Option<SoundGroup>,
    pub progress: SenderProgress,
    pub queue: CueQueue,
    pub reply: Request,
    pub after_progress: SenderProgress,
    pub after_queue: CueQueue,
    pub present: Option<Request>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OfferRow {
    pub id: String,
    pub group: Option<SoundGroup>,
    pub queue: CueQueue,
    pub cue: CueId,
    pub allowance: CueAllowance,
    pub sounds: Sounds,
    pub demo: DemoPlayback,
    pub power_bomb: ExplosionSuppression,
    pub after_queue: CueQueue,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrackFixture {
    pub state: TrackState,
    pub content: TrackContent,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgressRow {
    pub id: String,
    pub note: u8,
    pub gate: u8,
    pub duration: u8,
    pub ratio: u8,
    pub after_note: u8,
    pub after_gate: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<SongMix>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PhrasePosition {
    RootReturn,
    RepeatStart,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PhraseRow {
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
    pub mix: Option<SongMix>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RampRow {
    pub id: String,
    pub volume: u16,
    pub target: u8,
    pub length: u8,
    pub delta: i16,
    pub after_volume: u16,
    pub after_remaining: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<SongMix>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestartRow {
    pub id: String,
    pub root_completed: u8,
    pub master_loudness: u16,
    pub first: RestartRoot,
    pub second: RestartOther,
    pub after: RestartAfter,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<SongMix>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestartRoot {
    pub volume: u16,
    pub intro: IntroRow,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IntroRow {
    pub duration: u8,
    pub ramp_length: u8,
    pub ramp_target: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestartOther {
    pub volume: u16,
    pub intro_duration: u8,
    pub note_remaining: u8,
    pub repeat_remaining: u8,
    pub ramp_remaining: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RestartAfter {
    pub master_loudness: u16,
    pub first: PlayedRoot,
    pub second: PlayedOther,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayedRoot {
    pub note: u8,
    pub volume: u16,
    pub ramp_remaining: u8,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayedOther {
    pub note: u8,
    pub volume: u16,
    pub repeat_remaining: u8,
    pub ramp_remaining: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ControlKind {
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
pub(crate) struct ControlRow {
    pub id: String,
    pub kind: ControlKind,
    pub value: Option<u16>,
    pub after_value: Option<u16>,
    pub duration: Option<u8>,
    pub ratio: Option<u8>,
    pub voices: Option<BTreeSet<VoiceId>>,
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub after_left: Option<u16>,
    pub after_right: Option<u16>,
    pub after_enabled: Option<EchoWrites>,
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
    pub reserved_voices: Option<BTreeSet<EffectVoiceId>>,
    pub after_reserved_voices: Option<BTreeSet<EffectVoiceId>>,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<SongMix>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Decision {
    Prepare,
    Continue,
}
#[derive(Deserialize, PartialEq, Eq)]
pub(crate) enum StagedProtection {
    Interruptible,
    Protected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StagedRow {
    pub id: String,
    pub handled: Request,
    pub staged: Request,
    pub protection: StagedProtection,
    pub decision: Decision,
    pub after_handled: Request,
    pub after_reply: Request,
}
#[derive(Deserialize, PartialEq, Eq, Default)]
pub(crate) enum FirstPart {
    #[default]
    Live,
    Finished,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EffectRow {
    pub id: String,
    pub group: SoundGroup,
    pub pitch: EffectPitch,
    pub duration: EffectTurns,
    pub motion: Option<PitchMotion>,
    #[serde(default)]
    pub release: ReleaseHistory,
    pub turns: u16,
    pub after_pitch: Option<u8>,
    pub after_fraction: Option<u8>,
    pub after_instruction: Option<u8>,
    pub after_release: Option<u8>,
    pub prepared_remaining: Option<u8>,
    #[serde(default)]
    pub first_part: FirstPart,
    #[serde(default)]
    pub intro_parts: usize,
    #[serde(default)]
    pub loop_parts: usize,
    pub after_span: Option<usize>,
    #[serde(default)]
    pub occupied: BTreeSet<EffectVoiceId>,
    pub after_voices: Option<Vec<EffectVoiceId>>,
    pub after_owned: Option<usize>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct InactiveRampRow {
    pub id: String,
    pub first_target: u8,
    pub first_delta: i16,
    pub second_target: u8,
    pub second_delta: i16,
    pub music_turns: u16,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<SongMix>,
}
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(crate) enum AdmissionExpected {
    Refused,
    Admitted,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AdmissionRow {
    pub id: String,
    pub root: Vec<MusicEvent>,
    #[serde(default)]
    pub repeated: Vec<MusicEvent>,
    pub admission: AdmissionExpected,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResidentRow {
    pub id: String,
    pub resident_identity: String,
    pub resident_reply_alias: u8,
    pub tracks: Vec<TrackFixture>,
    pub mix: Option<SongMix>,
    pub turns: NonEmpty<ResidentTurn>,
    pub after_restarts: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ResidentTurn {
    pub expect_reply: u8,
}
#[derive(Clone, Copy, Deserialize)]
pub(crate) enum HistoryAction {
    AllocatePrior,
    Advance,
    PrepareOne,
    PrepareDoor,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryCut {
    pub history: ReleaseHistory,
    pub owned: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryStep {
    pub action: HistoryAction,
    pub expect: HistoryCut,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct HistoryRow {
    pub id: String,
    pub initial_history: ReleaseHistory,
    pub prior_parts: usize,
    pub steps: NonEmpty<HistoryStep>,
    pub prior_span: EffectSpan,
    pub one_span: EffectSpan,
    pub door_spans: Vec<EffectSpan>,
    pub door_external_voice: EffectVoiceId,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EchoRow {
    pub id: String,
    pub initial_echo: BTreeSet<VoiceId>,
    pub external_voices: BTreeSet<EffectVoiceId>,
    pub parts: usize,
    pub span: EffectSpan,
    pub release_history: ReleaseHistory,
    pub turns: u16,
    pub after_echo: BTreeSet<VoiceId>,
    pub after_voices: Vec<EffectVoiceId>,
    pub reselect_echo: BTreeSet<VoiceId>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameStep {
    pub offers: Vec<CueId>,
    pub cadence: FrameCadence,
    pub expect: FrameCut,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameCut {
    pub progress: SenderProgress,
    pub queue: CueQueue,
    pub request: Request,
    pub staged: Request,
    pub reply: Request,
    pub notes: Option<Vec<u8>>,
    pub music_reply: Option<u8>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FrameRow {
    pub id: String,
    pub source: Option<String>,
    pub group: SoundGroup,
    pub progress: SenderProgress,
    pub queue: CueQueue,
    pub request: Request,
    pub staged: Request,
    pub handled: Request,
    pub reply: Request,
    pub frames: NonEmpty<FrameStep>,
    pub tracks: Option<Vec<TrackFixture>>,
    pub mix: Option<SongMix>,
    pub resident_reply_alias: Option<u8>,
    pub music_reply: Option<u8>,
}

#[test]
fn transport_requires_cases_in_each_family() {
    let raw = vector_file::read("audio-transport").unwrap();
    let (before, history) = raw.split_once("[[effect_history]]").unwrap();
    let (_, after) = history.split_once("[[effect_echo]]").unwrap();
    let empty = format!("effect_history = []\n{before}[[effect_echo]]{after}");
    let error = toml::from_str::<Vectors>(&empty).err().unwrap();
    assert_ne!(
        error.to_string().find("expected at least one entry"),
        None,
        "{error}"
    );
}
