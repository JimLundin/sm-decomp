use core::num::Wrapping;

use types::{Fixed, Heading, Pair, Parts, Position, Px, fixed};

pub(crate) fn at_pixels(pixels: Pair<Px>, kept: Position) -> Position {
    Pair {
        x: fixed(pixels.x, kept.x.sub()),
        y: fixed(pixels.y, kept.y.sub()),
    }
}

pub(crate) const fn on_its_screen(Wrapping(pixel): Px) -> u8 {
    let [low, _] = pixel.to_le_bytes();
    low
}

pub(crate) fn on_screen(samus: Position, camera: Position) -> Position {
    let on_screen = |position: Fixed, origin: Fixed| {
        fixed(
            origin.pixel() + Wrapping(u16::from(on_its_screen(position.pixel()))),
            position.sub(),
        )
    };
    Pair {
        x: on_screen(samus.x, camera.x),
        y: on_screen(samus.y, camera.y),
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

pub(crate) fn settled(samus: Position, way: Heading) -> Position {
    let x = samus.x.pixel();
    let settled_x = match settle(way) {
        Settle::Stays => x,
        Settle::LeftEdge => x & !COLUMN_8_LAST,
        Settle::RightEdge => x | COLUMN_8_LAST,
    };
    Pair {
        x: fixed(settled_x, samus.x.sub()),
        y: samus.y,
    }
}

const CELL_2_FIRST: u8 = 16;
const CELL_2_LAST: u8 = 31;
const CELL_15_FIRST: u8 = 224;
const CELL_15_LAST: u8 = 239;
const CELL_LAST: Px = Wrapping(15);
const HALF_CELL: Px = Wrapping(8);

pub(crate) fn stepped_clear(samus: Position) -> Position {
    let Pair { x, y } = Pair {
        x: samus.x.pixel(),
        y: samus.y.pixel(),
    };
    let adjusted_x = match on_its_screen(x) {
        CELL_2_FIRST..=CELL_2_LAST => (x | CELL_LAST) + HALF_CELL,
        CELL_15_FIRST..=CELL_15_LAST => (x & !CELL_LAST) - HALF_CELL,
        _ => x,
    };
    let adjusted_y = match on_its_screen(y) {
        CELL_2_FIRST..=CELL_2_LAST => (y | CELL_LAST) + HALF_CELL,
        _ => y,
    };
    at_pixels(
        Pair {
            x: adjusted_x,
            y: adjusted_y,
        },
        samus,
    )
}
