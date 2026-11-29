#![cfg(not(doctest))]
//! The screens-blackout model, built from its behaviour spec alone.
//!
//! Samus reaches the elevator at the foot of the rotating shaft during the Ceres escape. The
//! scene stops her and freezes the escape clock, waits on the platform while the shaft keeps
//! running, dims the light to forced blank, saves the game and hands the scene to the station
//! explosion. The scheduler supplies each cut in parts (`Cut`): a cut that begins new work comes
//! in as `Cut::Begin`, and the scene decides whether it runs a room pass, offers the explosion its
//! turn or does nothing. Each part answers with the requests the scene makes of the other parts
//! of the game (`Request`), in order. The State it carries is
//! `types::ceres_blackout::BlackoutState`.

pub mod catalogue;
mod scene;

pub use scene::{
    Cut, MUSIC_STOP_DELAY, PLAY_FRAMES_PER_PASS, PassSprite, RANDOM_DRAWS_PER_PASS, Reach, Request,
    RoomPass, RoomWork, SILENCED_CHANNELS, SoundChannel, Surroundings, WorkIntervals, advance,
};
