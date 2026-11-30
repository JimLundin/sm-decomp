#![cfg(test)]

use core::cell::RefCell;
use core::convert::Infallible;
use core::num::Wrapping;
use samus_movement::{Frame, Rules, Samus};
use types::{
    Block, Buttons, Cell, Facing, Hitbox, Pair, Parity, Pose, Position, Radius, Set, Span,
    SpanLength, Sprite, Way, World,
};

struct Counting {
    asked: RefCell<Vec<(Span, u16)>>,
}

impl World for Counting {
    type Reason = Infallible;
    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Infallible> {
        let n = self.asked.borrow().len();
        self.asked.borrow_mut().push((span, 0));
        move || {
            let answered = &mut self.asked.borrow_mut()[n].1;
            *answered = answered.wrapping_add(1);
            Ok(Block::Solid)
        }
    }
    fn lets_through(&self, _: Cell, _: Way) -> Result<bool, Infallible> {
        Ok(false)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &[]
    }
}

#[test]
fn a_span_of_4096_cells_costs_the_cells_she_reads() {
    let made = Samus::appears(
        Position {
            x: Wrapping(0x0100_0000),
            y: Wrapping(0x0100_0000),
        },
        Facing::Right,
    );
    let mut samus = made.samus;
    let narrow: Radius = Pair {
        x: Wrapping(0),
        y: Wrapping(21),
    };
    let body = |_: Pose| narrow;
    let frame = Frame {
        view_left: Wrapping(0),
        getaway_slowdown: samus_movement::Slowdown::NONE,
        getaway_carry: types::ZERO,
        sprite_before_movement: Sprite::Plain,
        cinematic_active: false,
        pad: Buttons(0),
        pressed: Buttons(0),
        items: Set::default(),
        spin_turned_far: false,
        animation_ends: None,
        elevator_moving: false,
        parity: Parity::Even,
        body: &body,
        cannon_heading: &|_| None,
    };
    let room = Counting {
        asked: RefCell::new(Vec::new()),
    };
    let rules = Rules::default();
    let moves = samus.moves(&frame, &room, &rules).unwrap();
    samus.react(moves, None).unwrap();
    let asked = room.asked.into_inner();
    let whole_row = SpanLength::new(4_096).unwrap();
    let row: Vec<&(Span, u16)> = asked
        .iter()
        .filter(|(s, _)| s.length == whole_row)
        .collect();
    assert_eq!(row.len(), 1, "{asked:?}");
    assert_eq!(row[0].1, 1, "the row's cells answered");
    assert!(asked.iter().all(|(s, n)| *n <= s.length.get()), "{asked:?}");
}
