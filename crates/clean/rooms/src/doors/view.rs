use types::{Fixed, Heading, Oriented, PIXEL, Pair, Parts, Position, Px, ZERO};

use crate::placement::on_its_screen;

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
    let Oriented { along, across } = camera.along(way);
    let creep = match on_its_screen(across.pixel()) {
        0 => None,
        SCREEN_MIDDLE.. => Some(PIXEL),
        _ => Some(-PIXEL),
    }?;
    Some(Pair::from_along(way, along, across + creep))
}
