//! Spec: `HerMotionAsksSpans`. Asking a span costs only the cells she reads: the room answers
//! the cells of a span one after another as she reads them, and nothing she doesn't read, a
//! span of 4,096 cells included.

#![cfg(test)]

use core::cell::RefCell;
use core::convert::Infallible;
use core::num::Wrapping;
use samus_movement::{Frame, Rules, Samus};
use types::{
    Block, Buttons, Cell, Facing, Hitbox, Pair, Parity, Pose, Position, Radius, Set, Span,
    SpanLength, Sprite, Way, World,
};

/// A room solid everywhere, which keeps each span it is asked and how many of its cells it
/// answered.
struct Counting {
    /// Each span asked, in order, with the cells of it answered.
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

/// A body 0 px wide at a cell's left edge spans, by the count across her body, all 4,096 cells
/// of its row: her ground pull asks that span, and the first cell, solid, stops her. The room
/// answers that one cell alone, and no span answers more cells than it holds.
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
