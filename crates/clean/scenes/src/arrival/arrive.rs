use core::num::Wrapping;

use crate::arrival::state::{ArrivalStage, ArrivalState};
use render::{Colour, OwnerSets, Palette, SeenColours};
use types::{Facing, Pair, Px};

use crate::arrival::report::Arrival;
use crate::arrival::start::Start;
use crate::fade_rhythm::Rules;

const ARRIVAL_HEIGHT: Px = Wrapping(0);
const TURNED_BLACK: usize = 223;

pub fn arrives_at_the_top(
    state: &mut ArrivalState,
    start: &Start,
    suit: &SeenColours,
    goal: &Palette,
    sets: &OwnerSets,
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
        colours: screen_colours(suit, goal, sets),
    }
}

fn screen_colours(suit: &SeenColours, goal: &Palette, sets: &OwnerSets) -> Palette {
    let mut colours = goal.clone();
    colours.lay_over_sprite_set(sets.suit, suit);
    if let Some(colour) = colours.0.get_mut(TURNED_BLACK) {
        *colour = Colour::BLACK;
    }
    colours
}
