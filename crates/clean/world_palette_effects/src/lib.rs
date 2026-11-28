#![cfg(not(doctest))]
//! The colour effects: effects started and stopped on request, each running one advanced once
//! per finished frame, writing its timed samples of colours into the screen's palette.
//!
//! A cut is played in the order the spec's "Order that matters" gives: the cut is checked whole
//! first (Spec: `RefusedInput`), then its requests apply in the order they were made (Spec:
//! `EffectStarts`), then one advance runs for each finished frame it holds (Spec: `SampleShows`,
//! `AfterTheLastSample`).

mod advance;
pub mod catalogue;
mod refused;
mod requests;
mod rules;

use types::Palette;
use types::colour_effects::{ColourEffectsState, EffectContent};

pub use refused::Unsupported;
pub use requests::Request;
pub use rules::{PlaceCount, Rules};

/// Plays one cut: its requests, in order, then `finished_frames` advances one after another.
/// A lag cut has 0 finished frames, so it applies its requests and writes no colour.
///
/// # Errors
///
/// Spec: `RefusedInput`. `Unsupported` when the State is not one the spec admits, or a start
/// names an effect the content doesn't hold; the places and the palette are then unchanged.
pub fn play_cut(
    state: &mut ColourEffectsState,
    content: &EffectContent,
    rules: Rules,
    requests: &[Request],
    finished_frames: u8,
    palette: &mut Palette,
) -> Result<(), Unsupported> {
    refused::check_cut(state, content, requests)?;
    for request in requests {
        requests::apply(&mut state.places, *request, rules);
    }
    for _ in 0..finished_frames {
        advance::finished_frame(&mut state.places, content, palette);
    }
    Ok(())
}
