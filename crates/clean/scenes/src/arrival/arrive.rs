use core::num::Wrapping;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use types::{Colour, Facing, Pair, Palette, Px};

use crate::arrival::her_block::with_her_block;
use crate::arrival::report::Arrival;
use crate::arrival::rules::Rules;
use crate::arrival::start::{Start, SuitColours};

const ARRIVAL_HEIGHT: Px = Wrapping(0);
const TURNED_BLACK: usize = 223;

pub fn arrives_at_the_top(
    state: &mut ArrivalState,
    start: &Start,
    suit: &SuitColours,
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

fn screen_colours(suit: &SuitColours, goal: &Palette) -> Palette {
    let mut colours = with_her_block(goal, &suit.0);
    if let Some(colour) = colours.0.get_mut(TURNED_BLACK) {
        *colour = Colour::BLACK;
    }
    colours
}
