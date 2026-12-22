use core::num::Wrapping;

use serde::{Deserialize, Serialize};
use types::{Pair, Parts, Position, Px};

use super::front::FrontPicture;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftAnchor(pub Pair<Px>);

impl ShaftAnchor {
    pub(crate) fn prepared(self, shaken_view: Pair<Px>) -> Pair<Px> {
        Pair {
            x: shaken_view.x - self.0.x,
            y: shaken_view.y - self.0.y,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaftDeparture {
    pub aligned_start: Position,
}

impl ShaftDeparture {
    pub(crate) fn anchor(self) -> ShaftAnchor {
        ShaftAnchor(pixels(self.aligned_start))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackPreparation {
    ShaftSlide(Position),
    Ordinary { view: Position, shake: Pair<i16> },
}

const NO_SHAKE: Pair<i16> = Pair { x: 0, y: 0 };

impl BackPreparation {
    pub(crate) fn shaken_view(self, form: FrontPicture) -> Option<Pair<Px>> {
        let (view, shake) = match (self, form) {
            (Self::ShaftSlide(view), FrontPicture::Tiled | FrontPicture::Turning) => {
                (view, NO_SHAKE)
            }
            (Self::Ordinary { view, shake }, FrontPicture::Turning) => (view, shake),
            (Self::Ordinary { .. }, FrontPicture::Tiled) => return None,
        };
        let pixel_view = pixels(view);
        Some(Pair {
            x: pixel_view.x + Wrapping(shake.x.cast_unsigned()),
            y: pixel_view.y + Wrapping(shake.y.cast_unsigned()),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackScroll {
    pub prepared: Option<Pair<Px>>,
    pub publishable: Option<Pair<Px>>,
}

fn pixels(position: Position) -> Pair<Px> {
    Pair {
        x: position.x.pixel(),
        y: position.y.pixel(),
    }
}
