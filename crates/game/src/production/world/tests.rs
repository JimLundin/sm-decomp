use super::*;
use crate::production::tests::{cell, content};
use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay};
use world_blocks::{RoomCells, SlopeShape};

fn world(width: u8, cells: Vec<types::room_cell::RoomCell>) -> Result<MovementWorld, WorldFault> {
    MovementWorld::new(
        RoomCells::new(width, cells).unwrap(),
        content(SlopeShape::Square([[true; 2]; 2])),
        Vec::new(),
    )
}

fn reaching(way: StandInWay, reach: i8) -> types::room_cell::RoomCell {
    let mut stand_in = cell(CellKind::StandIn(way));
    stand_in.mark = Mark::Reach(reach);
    stand_in
}

#[test]
fn a_stand_in_chain_that_loops_is_refused() {
    let across = StandInWay::Across;
    let looped = world(2, vec![reaching(across, 1), reaching(across, -1)]);
    assert_eq!(looped, Err(WorldFault::StandInLoop(Pair { x: 0, y: 0 })));
    let ended = world(2, vec![reaching(across, 1), cell(CellKind::Solid)]).unwrap();
    assert_eq!(
        ended.one(Pair { x: 0, y: 0 }),
        Ok(Block::StandsFor(GridCell::new(1, 0)))
    );
}

#[test]
fn a_saved_world_loads_only_through_its_stand_in_check() {
    let across = StandInWay::Across;
    let saved = |cells| SavedWorld {
        cells: RoomCells::new(2, cells).unwrap(),
        content: content(SlopeShape::Square([[true; 2]; 2])),
        enemies: Vec::new(),
    };
    let looped = saved(vec![reaching(across, 1), reaching(across, -1)]);
    assert!(MovementWorld::try_from(looped).is_err());
    let ended = saved(vec![reaching(across, 1), cell(CellKind::Solid)]);
    let world = MovementWorld::try_from(ended).unwrap();
    assert_eq!(
        MovementWorld::try_from(SavedWorld::from(world.clone())),
        Ok(world)
    );
}

fn span(x: u16, y: u16, way: types::SpanWay, cells: u16) -> Span {
    Span {
        first: GridCell::new(x, y).unwrap(),
        way,
        length: types::SpanLength::new(cells).unwrap(),
    }
}

fn answers(world: &impl World<Reason = Refusal>, span: Span) -> Vec<Result<Block, Refusal>> {
    let mut cells = world.span(span);
    (0..span.length.get()).map(|_| cells()).collect()
}

#[test]
fn a_span_past_a_rows_end_reads_the_next_rows_and_past_the_cells_is_refused() {
    let world = world(
        2,
        vec![
            cell(CellKind::Air),
            cell(CellKind::Air),
            cell(CellKind::Solid),
            cell(CellKind::Air),
        ],
    )
    .unwrap();
    let across = span(1, 0, types::SpanWay::Right, 2);
    assert_eq!(answers(&world, across), [Ok(Block::Air), Ok(Block::Solid)]);
    let down = span(0, 1, types::SpanWay::Down, 2);
    assert_eq!(
        answers(&world, down),
        [Ok(Block::Solid), Err(Refusal::PastTheCells)]
    );
    assert_eq!(world.span(down)(), Ok(Block::Solid));
}

#[test]
fn within_rows_a_cell_past_a_rows_end_is_refused() {
    let world = world(2, vec![cell(CellKind::Air); 4]).unwrap();
    let rows = world.within_rows();
    let across = span(1, 0, types::SpanWay::Right, 2);
    assert_eq!(
        answers(&rows, across),
        [Ok(Block::Air), Err(Refusal::PastTheRow)]
    );
    let back = span(0, 1, types::SpanWay::Left, 2);
    assert_eq!(
        answers(&rows, back),
        [Ok(Block::Air), Err(Refusal::PastTheRow)]
    );
    assert_eq!(
        answers(&world.whole(), back),
        [Ok(Block::Air), Ok(Block::Air)]
    );
}

#[test]
fn a_touch_of_an_answered_cell_is_refused() {
    let bomb_block = CellKind::Reacting(ReactingKind {
        reacts_to: ReactsTo::Bombs,
        body: ReactingBody::Block,
    });
    let world = world(1, vec![cell(bomb_block)]).unwrap();
    let at = Pair { x: 0, y: 0 };
    assert_eq!(world.one(at), Ok(Block::Answered));
    assert_eq!(world.lets_through(at, Way::Look), Err(Refusal::PerTouch));
    assert_eq!(
        world
            .within_rows()
            .lets_through(Pair { x: 1, y: 0 }, Way::Look),
        Err(Refusal::PastTheRow)
    );
}
