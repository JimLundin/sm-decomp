use core::num::Wrapping;

use types::{Fixed, Heading, PIXEL, Pair, Parts, Position, Px, ZERO, px};

use crate::doors::passage::Arrival;
use crate::placement::{at_pixels, on_its_screen};

pub(crate) fn toward(way: Heading, amount: Fixed) -> Pair<Fixed> {
    let signed = match way {
        Heading::Down | Heading::Right => amount,
        Heading::Left | Heading::Up => -amount,
    };
    Pair::from_along(way, signed, ZERO)
}

pub(crate) fn plus(position: Position, by: Pair<Fixed>) -> Position {
    Pair {
        x: position.x + by.x,
        y: position.y + by.y,
    }
}

pub(crate) fn pixels(position: Position) -> Pair<Px> {
    Pair {
        x: position.x.pixel(),
        y: position.y.pixel(),
    }
}

const SCREEN_MIDDLE: u8 = 128;

pub(crate) fn squared(camera: Position, way: Heading) -> Option<Position> {
    let (along, across) = camera.along(way);
    let creep = match on_its_screen(across.pixel()) {
        0 => return None,
        place if place >= SCREEN_MIDDLE => PIXEL,
        _ => -PIXEL,
    };
    Some(Pair::from_along(way, along, across + creep))
}

struct SetOff {
    back: Px,
    lowered: Px,
}

const fn set_off(way: Heading) -> SetOff {
    match way {
        Heading::Down => SetOff {
            back: Wrapping(224),
            lowered: Wrapping(0),
        },
        Heading::Left | Heading::Right => SetOff {
            back: Wrapping(256),
            lowered: Wrapping(0),
        },
        Heading::Up => SetOff {
            back: Wrapping(255),
            lowered: Wrapping(32),
        },
    }
}

pub(crate) fn setting_off(arrival: &mut Arrival, camera: Position) -> Position {
    let SetOff { back, lowered } = set_off(arrival.way);
    let view = plus(
        at_pixels(arrival.view, camera),
        toward(arrival.way, -px(back)),
    );
    arrival.view.y += lowered;
    view
}
