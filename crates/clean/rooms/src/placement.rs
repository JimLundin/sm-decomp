use core::num::Wrapping;
use core::ops::RangeInclusive;

use types::{Fixed, Heading, Pair, Parts, Position, Px, fixed};

pub fn at_pixels(pixels: Pair<Px>, kept: Position) -> Position {
    Pair {
        x: fixed(pixels.x, kept.x.sub()),
        y: fixed(pixels.y, kept.y.sub()),
    }
}

pub const fn on_its_screen(pixel: Px) -> u8 {
    let [low, _] = pixel.0.to_le_bytes();
    low
}

pub fn on_screen(her: Position, camera: Position) -> Position {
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
    let Pair { x, y } = Pair {
        x: her.x.pixel(),
        y: her.y.pixel(),
    };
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
