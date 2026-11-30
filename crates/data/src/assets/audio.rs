pub use types::audio::{
    Articulation, Content, CueId, EffectClip, EffectPartContent, EffectPitch, EffectSpan,
    EffectTurns, EffectVoiceId, MusicEvent, MusicTurns, MusicalPitch, PitchMotion, PitchOffset,
    ResidentMusicReply, SoundGroup, TimbreId, TrackContent, VoiceId,
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ResidentAudio {
    pub content: Content,
    pub music_reply: ResidentMusicReply,
    pub echo_delay: u8,
    pub instruments: Vec<Instrument>,
    pub samples: Vec<SampleSource>,
    pub aliases: Vec<CueAlias>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Instrument {
    pub sample: SampleId,
    pub envelope: Envelope,
    pub pitch_scale: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SampleId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Envelope {
    pub attack_decay: u8,
    pub sustain: u8,
    pub gain: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SampleSource {
    pub frames: u32,
    pub loop_from: Option<u32>,
    pub source_sha256: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CueAlias {
    pub group: SoundGroup,
    pub byte: u8,
    pub cue: CueId,
}
