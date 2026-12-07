use core::num::Wrapping;
use core::ops::RangeInclusive;

use types::{Fixed, Heading, PIXEL, Pair, Parts, Position, Px, ZERO, fixed, px};

use crate::doors::passage::Arrival;

pub fn toward(way: Heading, amount: Fixed) -> Pair<Fixed> {
    let signed = match way {
        Heading::Down | Heading::Right => amount,
        Heading::Left | Heading::Up => -amount,
    };
    Pair::from_along(way, signed, ZERO)
}

pub fn plus(position: Position, by: Pair<Fixed>) -> Position {
    Pair {
        x: position.x + by.x,
        y: position.y + by.y,
    }
}

pub fn pixels(position: Position) -> Pair<Px> {
    Pair {
        x: position.x.pixel(),
        y: position.y.pixel(),
    }
}

pub fn at_pixels(pixels: Pair<Px>, kept: Position) -> Position {
    Pair {
        x: fixed(pixels.x, kept.x.sub()),
        y: fixed(pixels.y, kept.y.sub()),
    }
}

const fn on_its_screen(pixel: Px) -> u8 {
    let [low, _] = pixel.0.to_le_bytes();
    low
}

const SCREEN_MIDDLE: u8 = 128;

pub fn squared(camera: Position, way: Heading) -> Option<Position> {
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

pub fn setting_off(arrival: &mut Arrival, camera: Position) -> Position {
    let SetOff { back, lowered } = set_off(arrival.way);
    let view = plus(
        at_pixels(arrival.view, camera),
        toward(arrival.way, -px(back)),
    );
    arrival.view.y += lowered;
    view
}

pub fn place(her: Position, camera: Position) -> Position {
    let on_screen = |her: Fixed, camera: Fixed| {
        fixed(
            camera.pixel() + Wrapping(u16::from(on_its_screen(her.pixel()))),
            her.sub(),
        )
    };
    Pair {
        x: on_screen(her.x, camera.x),
        y: on_screen(her.y, camera.y),
    }
}

enum Settle {
    Stays,
    LeftEdge,
    RightEdge,
}

const fn settle(way: Heading) -> Settle {
    match way {
        Heading::Down | Heading::Up => Settle::Stays,
        Heading::Left => Settle::LeftEdge,
        Heading::Right => Settle::RightEdge,
    }
}

const COLUMN_8_LAST: Px = Wrapping(7);

pub fn settled(her: Position, way: Heading) -> Position {
    let x = her.x.pixel();
    let x = match settle(way) {
        Settle::Stays => x,
        Settle::LeftEdge => x & !COLUMN_8_LAST,
        Settle::RightEdge => x | COLUMN_8_LAST,
    };
    Pair {
        x: fixed(x, her.x.sub()),
        y: her.y,
    }
}

const SECOND_CELL: RangeInclusive<u8> = 16..=31;
const SECOND_LAST_CELL: RangeInclusive<u8> = 224..=239;
const CELL_LAST: Px = Wrapping(15);
const HALF_CELL: Px = Wrapping(8);

pub fn stepped_clear(her: Position) -> Position {
    let Pair { x, y } = pixels(her);
    let x = if SECOND_CELL.contains(&on_its_screen(x)) {
        (x | CELL_LAST) + HALF_CELL
    } else if SECOND_LAST_CELL.contains(&on_its_screen(x)) {
        (x & !CELL_LAST) - HALF_CELL
    } else {
        x
    };
    let y = if SECOND_CELL.contains(&on_its_screen(y)) {
        (y | CELL_LAST) + HALF_CELL
    } else {
        y
    };
    at_pixels(Pair { x, y }, her)
}
