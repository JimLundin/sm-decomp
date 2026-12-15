mod advance;
mod refused;
mod requests;
mod rules;

use render::Palette;
use render::colour_effects::{ColourEffectsState, EffectContent};

pub use refused::{Unsupported, check_state};
pub use requests::Request;
pub use rules::Rules;

#[derive(Clone, Copy)]
pub struct Cut<'a> {
    pub content: &'a EffectContent,
    pub rules: Rules,
    pub requests: &'a [Request],
    pub finished_frames: u8,
}

pub fn play_cut(
    state: &mut ColourEffectsState,
    palette: &mut Palette,
    cut: Cut<'_>,
) -> Result<(), Unsupported> {
    let Cut {
        content,
        rules,
        requests,
        finished_frames,
    } = cut;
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
