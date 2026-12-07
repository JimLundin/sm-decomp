use enum_map::Enum;
use types::{Cell, Set};

use crate::cells::RoomCells;
use crate::drawing::View;
use crate::inputs::{Request, Run};
use crate::places::{OtherParts, Place, PlaceNumber, Places};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Motion {
    Dashing,
    Shinesparking,
    ScrewAttacking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub requests: &'a [Request],
    pub moving: Set<Motion>,
    pub run: Run,
    pub view: View,
    pub others: &'a OtherParts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    OutsideTheRoom(Cell),
    DrawAtPlaceNotHeld(PlaceNumber),
    TwoDrawsAtPlace(PlaceNumber),
}

impl Frame<'_> {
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
