//! What one frame gives the model (spec §1.3), beyond the rules and the room's content, and the
//! frames the model refuses, which then change nothing.

use types::{Cell, Motion, Set};

use crate::cells::RoomCells;
use crate::drawing::View;
use crate::inputs::{Request, Run};
use crate::places::{OtherParts, Place, PlaceNumber, Places};

/// What one frame gives the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    /// The frame's requests, in the frame's order (§7).
    pub requests: &'a [Request],
    /// How she moves: dashing, shinesparking, screw attacking.
    pub moving: Set<Motion>,
    /// Whether the run comes or is paused.
    pub run: Run,
    /// The view the camera left the frame before, which the run draws against.
    pub view: View,
    /// What the frame's other parts queue and draw.
    pub others: &'a OtherParts,
}

/// Why the model refuses a frame or a room's start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A request or a placement names a cell past the room's edge, which the spec rules out:
    /// what her motion and her weapons meet there is theirs (§1.3, §8), and the room's loading
    /// places nothing there (R2).
    OutsideTheRoom(Cell),
    /// `DrawsByPlace`: another part's draw names a place that holds no other part's reaction.
    DrawAtPlaceNotHeld(PlaceNumber),
    /// `DrawsByPlace`: two of the other parts' draws name one place.
    TwoDrawsAtPlace(PlaceNumber),
}

impl Frame<'_> {
    /// Why the model refuses this frame, if it does, as it finds the room's `cells` and the
    /// `places`: a request that names a cell past the room's edge, or other parts' draws that
    /// `DrawsByPlace` refuses.
    #[must_use]
    pub fn refusal(&self, cells: &RoomCells, places: &Places) -> Option<Refused> {
        let outside = self.requests.iter().find_map(|request| match *request {
            Request::Meets { cell, .. } if cells.get(cell).is_none() => {
                Some(Refused::OutsideTheRoom(cell))
            }
            Request::Meets { .. } | Request::OtherPart => None,
        });
        outside.or_else(|| self.draws_refusal(places))
    }

    /// `DrawsByPlace`: why the frame's other parts' draws are refused, if they are: a draw that
    /// names a place holding no other part's reaction as the frame finds the places, or two draws
    /// naming one place. Nothing in a frame frees another part's place, and the place a start of
    /// the frame takes is known only once the frame has given it, so the places the frame finds
    /// are the ones its draws may name.
    fn draws_refusal(&self, places: &Places) -> Option<Refused> {
        let draws = &self.others.draws;
        draws.iter().enumerate().find_map(|(order, draw)| {
            let mut earlier = draws.iter().take(order);
            if earlier.any(|other| other.place == draw.place) {
                return Some(Refused::TwoDrawsAtPlace(draw.place));
            }
            (places.0.get(draw.place.get()) != Some(&Place::OtherPart))
                .then_some(Refused::DrawAtPlaceNotHeld(draw.place))
        })
    }
}
