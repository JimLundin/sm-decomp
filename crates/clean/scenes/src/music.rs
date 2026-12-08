use sound::{MusicChange, MusicDelay, MusicPasses, MusicRequest};

const PASSES_AFTER_ITS_SET: u16 = 14;

pub const AFTER_ITS_SET: MusicDelay = MusicDelay::After(MusicPasses::of::<PASSES_AFTER_ITS_SET>());

pub const MUSIC_STOPS: MusicRequest = MusicRequest {
    change: MusicChange::Silence,
    delay: MusicDelay::Usual,
};
