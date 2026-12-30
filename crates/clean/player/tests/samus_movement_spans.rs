#![cfg(test)]

use core::num::Wrapping;
use player::movement::{MovementFrame, MovementRules, Outcome, Refused, Samus, Unmoved};
use player::pose::{Pose, Sprite};
use types::{
    Block, Buttons, Cell, Facing, GridCell, Hitbox, Pair, Parity, Position, Radius, Set, Span,
    SpanCell, SpanLength, Way, World,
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

impl World for SolidRoom {
    type Reason = Overread;
    fn span(&self, span: Span) -> impl FnMut() -> Result<SpanCell, Overread> {
        let whole_row_limit = if span.length == SpanLength::new(WHOLE_ROW).unwrap() {
            Some(u16::from(self.one_cell_row == Some(span)))
        } else {
            None
        };
        let mut cells = span.geometric_cells().enumerate();
        move || {
            let (number, cell) = cells.next().ok_or(Overread::Span(span))?;
            answer(span, number, cell, whole_row_limit)
        }
    }
    fn lets_through(&self, _: Cell, _: Way) -> Result<types::TouchPassage, Overread> {
        Ok(types::TouchPassage::Blocked)
    }
    fn solid_enemies(&self) -> &[Hitbox] {
        &[]
    }
}

fn answer(
    span: Span,
    number: usize,
    cell: GridCell,
    whole_row_limit: Option<u16>,
) -> Result<SpanCell, Overread> {
    if matches!(whole_row_limit, Some(limit) if number >= usize::from(limit)) {
        Err(Overread::Row(span))
    } else {
        Ok(SpanCell {
            cell: cell.into(),
            block: Block::Solid,
        })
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
    let mut body = narrow_body;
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
        cannon_heading: &no_cannon_heading,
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
    let row = match refused {
        Err(Unmoved::Refused(Refused {
            reason: Overread::Row(row),
            ..
        })) => Some(row),
        Err(
            Unmoved::Refused(Refused {
                reason: Overread::Span(_),
                ..
            })
            | Unmoved::UnknownPose(_),
        )
        | Ok(_) => None,
    };
    assert_ne!(row, None, "she reads no whole row: {refused:?}");
    let read = first_step(&SolidRoom { one_cell_row: row });
    assert_eq!(read.as_ref().err(), None, "{read:?}");
}

const fn narrow_body(_: Pose) -> Radius {
    Pair {
        x: Wrapping(0),
        y: Wrapping(21),
    }
}

const fn no_cannon_heading(_: Pose) -> Option<types::weapons::FiringDirection> {
    None
}
