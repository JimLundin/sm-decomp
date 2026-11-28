//! Spec: `ArrivesAtTheTop`. Her arrival at the top of the station's shaft.

use core::num::Wrapping;

use types::arrival::{ArrivalStage, ArrivalState};
use types::{Colour, Facing, Pair, Palette, Px};

use crate::her_block::with_her_block;
use crate::report::Arrival;
use crate::rules::Rules;
use crate::start::{Start, SuitColours};

/// Her height as she arrives: the top of the room.
const ARRIVAL_HEIGHT: Px = Wrapping(0);
/// The colour the arrival turns black.
const TURNED_BLACK: usize = 223;

/// Spec: `ArrivesAtTheTop`. On the frame the start is ready she appears at the start's x at the
/// top of the room, standing still and facing the screen; the pad is placed with her there, the
/// screen's colours go up and the mini-map shows. The fade's count starts from the rhythm and
/// the brightness is left as it is, so the fade in begins on the next frame.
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

/// Spec: `ArrivesAtTheTop`. The screen's colours at the arrival: every colour takes its goal,
/// then her block takes her suit's sixteen and colour 223 turns black.
///
/// The goal itself is left alone, so her colours show her suit's even where the goal holds
/// others, and colour 223 is black while its goal keeps the room's colour: a later fade heads
/// for the goal, not for what the arrival put up.
fn screen_colours(suit: &SuitColours, goal: &Palette) -> Palette {
    let mut colours = with_her_block(goal, &suit.0);
    if let Some(colour) = colours.0.get_mut(TURNED_BLACK) {
        *colour = Colour::BLACK;
    }
    colours
}
