use core::num::Wrapping;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use render::{Colour, Palette};
use types::{Facing, Pair, Px};

use crate::arrival::her_block::with_her_block;
use crate::arrival::report::Arrival;
use crate::arrival::start::{ArrivalSuitColours, Start};
use crate::fade_rhythm::Rules;

const ARRIVAL_HEIGHT: Px = Wrapping(0);
const TURNED_BLACK: usize = 223;

pub fn arrives_at_the_top(
    state: &mut ArrivalState,
    start: &Start,
    suit: &ArrivalSuitColours,
    goal: &Palette,
    rules: Rules,
) -> Arrival {
    state.stage = ArrivalStage::FadingIn;
    state.count = rules.rhythm;
    Arrival {
        place: Pair {
            x: start.place.x,
            y: ARRIVAL_HEIGHT,
        },
        facing: Facing::Screen,
        colours: screen_colours(suit, goal),
    }
}

fn screen_colours(suit: &ArrivalSuitColours, goal: &Palette) -> Palette {
    let mut colours = with_her_block(goal, &suit.0);
    if let Some(colour) = colours.0.get_mut(TURNED_BLACK) {
        *colour = Colour::BLACK;
    }
    colours
}
