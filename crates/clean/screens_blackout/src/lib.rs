#![cfg(not(doctest))]

mod scene;

pub use scene::{
    Cut, MUSIC_STOP_DELAY, PLAY_FRAMES_PER_PASS, PassSprite, RANDOM_DRAWS_PER_PASS, Reach, Request,
    RoomPass, RoomWork, SILENCED_CHANNELS, SoundChannel, Surroundings, WorkIntervals, advance,
};
