#![cfg(not(doctest))]
//! The samus-intro-turns model, built from its behaviour spec: what Samus's turns in the intro
//! fight remember of her, and what the recorded controls' authority decides on each turn.
//!
//! Her State ([`IntroTurnsState`]) is her cached body radius, her last two remembered poses and
//! her previous centre. Her creation makes it afresh; a room start places her and hands her the
//! room's previous centre; each turn samples her body, records the handoff's placement and the
//! pose chooser's resolved choice, and answers which of her item controls and weapons run.
//!
//! A turn runs in this order, the caller calling each step as it comes:
//! 1. [`IntroTurnsState::sample_body`], before any input or pose change;
//! 2. on the handoff's turn, the placement: [`PoseHistory::remember`] of the pose she is
//!    placed in, after samus-appearance has read [`PoseHistory::last`] for her clip;
//! 3. the pad's choice with the cannon and item controls: [`PoseHistory::remember`] of a
//!    resolved choice, and [`control_turn`] for what runs;
//! 4. movement and animation, which are samus-movement's and samus-appearance's.

mod catalogue;
mod control;
mod state;

pub use catalogue::{Behaviour, BehaviourId, CATALOGUE};
pub use control::{ControlTurn, control_turn};
pub use state::{IntroTurnsState, PoseBodies, PoseHistory};
