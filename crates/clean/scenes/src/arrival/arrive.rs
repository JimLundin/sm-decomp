use core::num::Wrapping;

use render::{Colour, OwnerSets, Palette, SeenColours};
use types::{Facing, Pair, Px};

use crate::arrival::report::Arrival;
use crate::arrival::start::Start;

const ARRIVAL_HEIGHT: Px = Wrapping(0);
const TURNED_BLACK: usize = 223;

pub(crate) fn at_the_top(
    start: &Start,
    suit: &SeenColours,
    goal: &Palette,
    sets: &OwnerSets,
) -> Arrival {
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
    let Palette(slots) = &mut colours;
    if let Some(colour) = slots.get_mut(TURNED_BLACK) {
        *colour = Colour::BLACK;
    }
    colours
}
