#![cfg(not(doctest))]

pub mod appearance;
mod frame;
pub mod health;
pub mod intro_entry;
pub mod intro_turns;
pub mod movement;

pub use frame::{
    HerPoses, PlayerContent, PlayerFrame, PlayerReport, State, Unplayed, appearance_inputs,
};
pub mod pose;
