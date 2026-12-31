use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::bounded::add_words;
use types::{Cell, GridCell, Pair, Parts, Position, Px};

use super::lines::{LevelLine, LineAxis};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrontPicture {
    Tiled,
    Turning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassagePicture {
    KeepsOldFront,
    FollowsDestination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FrontMode {
    Tiled,
    NoTiledFront,
}

impl FrontMode {
    pub(crate) const fn of(form: FrontPicture, passage: PassagePicture) -> Self {
        match (passage, form) {
            (PassagePicture::KeepsOldFront, FrontPicture::Tiled | FrontPicture::Turning)
            | (PassagePicture::FollowsDestination, FrontPicture::Tiled) => Self::Tiled,
            (PassagePicture::FollowsDestination, FrontPicture::Turning) => Self::NoTiledFront,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontAlignment(pub Pair<Px>);

impl FrontAlignment {
    pub const NONE: Self = Self(Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    });

    pub(crate) fn placed(self, line: LevelLine, service_view: Position) -> PlacedLine {
        let in_picture = GridCell::holding(Pair {
            x: service_view.x.pixel() + self.0.x,
            y: service_view.y.pixel() + self.0.y,
        });
        let edge = u16::from(line.edge.get());
        let cell = Cell::from(in_picture);
        let moved = add_words(line.axis.along(cell), edge).value.get();
        let first_block = line.axis.with_along(cell, moved);
        PlacedLine {
            axis: line.axis,
            first_block,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontDeparture {
    pub aligned_start: Position,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrontPreparation {
    pub view: Position,
    pub shake: Pair<i16>,
}

impl FrontPreparation {
    pub(crate) fn prepared(self, FrontAlignment(offset): FrontAlignment) -> Pair<Px> {
        Pair {
            x: self.view.x.pixel() + offset.x,
            y: self.view.y.pixel() + offset.y,
        }
        .shifted(self.shake)
    }
}

impl FrontDeparture {
    pub(crate) fn alignment(self, prior_front_scroll: Pair<Px>) -> FrontAlignment {
        FrontAlignment(Pair {
            x: prior_front_scroll.x - self.aligned_start.x.pixel(),
            y: prior_front_scroll.y - self.aligned_start.y.pixel(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedLine {
    pub axis: LineAxis,
    pub first_block: Cell,
}
