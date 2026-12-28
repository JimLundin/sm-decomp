#![cfg(not(doctest))]
pub mod audio;
pub mod pitch;
pub use crate::audio::{
    Articulation, Content, CueAllowance, CueId, CueQueue, EchoWrites, EffectClip,
    EffectPartContent, EffectPitch, EffectSpan, EffectTurns, EffectVoiceId, GroupState, LivePart,
    Loudness, LoudnessRamp, MusicEvent, MusicTurns, MusicalPitch, OfferPermission, PartState,
    PitchMotion, PitchOffset, Playback, QueueOverfull, ReleaseHistory, ReleaseMemory, Request,
    ResidentMusicReply, SenderProgress, SenderState, SongMix, SongState, SoundGroup, State,
    TimbreId, TrackContent, TrackPosition, TrackState, VoiceId, count_down,
};
mod admission;
mod effect_bank;
mod effects;
pub mod frame;
mod music;
mod music_request;
mod refusal;
pub mod sender;
pub use admission::Admission;
pub use effect_bank::{
    EffectBank, EffectBankError, EffectBankRow, EffectOccasion, EffectOffer, EffectRefusal,
    OfferRule,
};
pub use music::ramp_from;
pub use music_request::{
    ActiveMusicChange, MusicAdmission, MusicBank, MusicBankError, MusicBankRow, MusicChange,
    MusicCheckpointError, MusicEffectHold, MusicEffects, MusicHeard, MusicOfferError,
    MusicOfferResult, MusicPasses, MusicPassesLeft, MusicPlace, MusicQueueSize, MusicReply,
    MusicRequest, MusicRequestCheckpoint, MusicRequestState, MusicSelection, MusicSet, MusicSetId,
    MusicTrack, MusicTrackSelection, MusicWaiting, NoMusicSetLoading, PreparedMusicRequest,
    SharedTrackId, WaitingMusicChange,
};
pub use refusal::Inadmissible;
pub use sender::{
    DemoPlayback, EffectBatch, EffectDisposition, EffectOfferResult, EffectSender, EffectService,
    EffectServiceResult, EffectWork, ExplosionSuppression, OfferCurrent, PopulationSoundOffers,
    SenderCheckpoint, SenderWork, Sounds, SoundsWaiting,
};
