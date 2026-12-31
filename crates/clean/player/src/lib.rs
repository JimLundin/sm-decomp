#![cfg(not(doctest))]

pub mod appearance;
pub mod controls;
pub mod equipment;
mod frame;
pub mod health;
pub mod intro_entry;
pub mod intro_turns;
pub mod movement;

pub use appearance::PlayerSoundOffers;
pub use frame::{
    ControlDraw, FrameTurn, PlayerContent, PlayerFrame, PlayerReport, SamusPoses, State, Unplayed,
    appearance_inputs,
};
pub mod pose;
