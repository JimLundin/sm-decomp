#![cfg(not(doctest))]
pub mod audio;
pub mod pitch;
pub use crate::audio::CueAllowance as QueueAllowance;
pub use crate::audio::{
    Articulation, Content, CueAllowance, CueId, CueQueue, EchoWrites, EffectClip,
    EffectPartContent, EffectPitch, EffectSpan, EffectTurns, EffectVoiceId, GroupState, LivePart,
    Loudness, LoudnessRamp, MusicEvent, MusicTurns, MusicalPitch, OfferPermission, PartState,
    PitchMotion, PitchOffset, Playback, QUEUE_CAPACITY, QueueOverfull, ReleaseHistory,
    ReleaseMemory, Request, ResidentMusicReply, SenderProgress, SenderState, SongMix, SongState,
    SoundGroup, State, TimbreId, TrackContent, TrackPosition, TrackState, VoiceId, count_down,
};
mod admission;
mod effects;
pub mod frame;
mod music;
mod music_request;
mod sender;
pub use admission::{Admission, Inadmissible};
pub use music::ramp_from;
pub use music_request::{
    ActiveMusicChange, MusicAdmission, MusicBank, MusicBankError, MusicBankRow, MusicChange,
    MusicCheckpointError, MusicEffectHold, MusicEffects, MusicHeard, MusicOfferError,
    MusicOfferResult, MusicPasses, MusicPassesLeft, MusicPlace, MusicQueueSize, MusicReply,
    MusicRequest, MusicRequestCheckpoint, MusicRequestState, MusicSelection, MusicSet, MusicTrack,
    MusicTrackSelection, MusicWaiting, NoMusicSetLoading, PreparedMusicRequest, WaitingMusicChange,
};
pub use sender::{
    DemoPlayback, ExplosionSuppression, Offer, OfferCurrent, RUMBLE_ALLOWANCE, RumbleCue,
    RumbleHold, RumbleRelease, RumbleSender, RumbleTurn, Sounds, offer, serve,
};
