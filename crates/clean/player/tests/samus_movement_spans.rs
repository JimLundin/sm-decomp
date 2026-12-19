#![cfg(test)]

use core::num::Wrapping;
use player::movement::{MovementFrame, MovementRules, Outcome, Refused, Samus, Unmoved};
use player::pose::{Pose, Sprite};
use types::{
    Block, Buttons, Cell, Facing, Hitbox, Pair, Parity, Position, Radius, Set, Span, SpanLength,
    Way, World,
};

const WHOLE_ROW: u16 = 4_096;

struct SolidRoom {
    one_cell_row: Option<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overread {
    Span(Span),
    Row(Span),
}

fn answer(span: Span, answered: &mut u16, whole_row_limit: Option<u16>) -> Result<Block, Overread> {
    if *answered >= span.length.get() {
        return Err(Overread::Span(span));
    }
    if matches!(whole_row_limit, Some(limit) if *answered >= limit) {
        return Err(Overread::Row(span));
    }
    *answered = answered.wrapping_add(1);
    Ok(Block::Solid)
}

impl World for SolidRoom {
    type Reason = Overread;
    fn span(&self, span: Span) -> impl FnMut() -> Result<Block, Overread> {
        let whole_row_limit = if span.length == SpanLength::new(WHOLE_ROW).unwrap() {
            Some(u16::from(self.one_cell_row == Some(span)))
        } else {
            None
        };
        let mut answered = 0;
        move || answer(span, &mut answered, whole_row_limit)
    }
    fn lets_through(&self, _: Cell, _: Way) -> Result<bool, Overread> {
        Ok(false)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &[]
    }
}

fn first_step(room: &SolidRoom) -> Result<Outcome, Unmoved<Overread>> {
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
    let mut body = |_: Pose| narrow;
    let frame = MovementFrame {
        view_left: Wrapping(0),
        getaway_slowdown: player::movement::GetawaySlowdown::NONE,
        getaway_carry: types::ZERO,
        sprite_before_movement: Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: Buttons(0),
        pressed: Buttons(0),
        items: Set::default().into(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        animation_ends: None,
        elevator: player::movement::ElevatorMotion::Held,
        parity: Parity::Even,
        cannon_heading: &|_| None,
    };
    let rules = MovementRules::default();
    let moves = samus.moves(player::movement::MovementTurn::new(
        &frame, &mut body, room, &rules,
    ))?;
    Ok(samus.react(moves, None)?)
}

#[test]
fn a_span_of_4096_cells_costs_the_cells_she_reads() {
    let refused = first_step(&SolidRoom { one_cell_row: None });
    let Err(Unmoved::Refused(Refused {
        reason: Overread::Row(row),
        ..
    })) = refused
    else {
        panic!("she reads no whole row: {refused:?}");
    };
    let read = first_step(&SolidRoom {
        one_cell_row: Some(row),
    });
    assert!(read.is_ok(), "{read:?}");
}
