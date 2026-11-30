#![cfg(not(doctest))]

mod advance;
mod refused;
mod requests;
mod rules;

use types::Palette;
use types::colour_effects::{ColourEffectsState, EffectContent};

pub use refused::{Unsupported, check_state};
pub use requests::Request;
pub use rules::Rules;

pub fn play_cut(
    state: &mut ColourEffectsState,
    content: &EffectContent,
    rules: Rules,
    requests: &[Request],
    finished_frames: u8,
    palette: &mut Palette,
) -> Result<(), Unsupported> {
    check_state(state, content, rules)?;
    refused::check_requests(content, requests)?;
    for request in requests {
        requests::apply(&mut state.places, *request);
    }
    for _ in 0..finished_frames {
        advance::finished_frame(&mut state.places, content, palette);
    }
    Ok(())
}
