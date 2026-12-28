use serde::{Deserialize, Serialize};
use types::{Cell, Set};

use crate::cells::RoomCells;
use crate::drawing::View;
use crate::inputs::{Motion, Request, Run};
use crate::places::{OtherDraw, OtherParts, Place, PlaceNumber, Places};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub requests: &'a [Request],
    pub moving: Set<Motion>,
    pub run: Run,
    pub view: View,
    pub others: &'a OtherParts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refused {
    OutsideTheRoom(Cell),
    DrawAtPlaceNotHeld(PlaceNumber),
    TwoDrawsAtPlace(PlaceNumber),
}

impl Frame<'_> {
    #[must_use]
    pub fn refusal(&self, cells: &RoomCells, places: &Places) -> Option<Refused> {
        let outside = self.requests.iter().find_map(|&request| match request {
            Request::Meets { cell, .. } => match cells.get(cell) {
                Some(_) => None,
                None => Some(Refused::OutsideTheRoom(cell)),
            },
            Request::OtherPart => None,
        });
        outside.or_else(|| self.draws_refusal(places))
    }

    fn draws_refusal(&self, places: &Places) -> Option<Refused> {
        self.others
            .draws
            .iter()
            .enumerate()
            .find_map(|(order, draw)| self.draw_refusal(places, order, draw))
    }

    fn draw_refusal(&self, places: &Places, order: usize, draw: &OtherDraw) -> Option<Refused> {
        let duplicate = self
            .others
            .draws
            .iter()
            .take(order)
            .find(|other| other.place == draw.place)
            .map(|_| Refused::TwoDrawsAtPlace(draw.place));
        duplicate.or_else(|| match places.at(draw.place) {
            Some(Place::OtherPart) => None,
            Some(Place::Free | Place::Running(_) | Place::Scroll(_) | Place::HeldUntilRun)
            | None => Some(Refused::DrawAtPlaceNotHeld(draw.place)),
        })
    }
}
