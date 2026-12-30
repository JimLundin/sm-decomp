use super::{Block, GridCell, MotionRefusal, MovementWorld, SavedWorld, Span, World, WorldFault};
use crate::production::tests::{cell, content};
use tilemap::RoomCells;
use types::Pair;
use types::room_cell::{CellKind, Mark, ReactingBody, ReactingKind, ReactsTo, StandInWay};

fn world(width: u8, cells: Vec<types::room_cell::RoomCell>) -> Result<MovementWorld, WorldFault> {
    MovementWorld::new(RoomCells::new(width, cells).unwrap(), content(), Vec::new())
}

fn reaching(way: StandInWay, reach: i8) -> types::room_cell::RoomCell {
    types::room_cell::RoomCell {
        mark: Mark::Reach(reach),
        ..cell(CellKind::StandIn(way))
    }
}

#[test]
fn a_stand_in_chain_that_loops_is_refused() {
    let across = StandInWay::Across;
    let looped = world(2, Vec::from([reaching(across, 1), reaching(across, -1)]));
    assert_eq!(looped, Err(WorldFault::StandInLoop(Pair { x: 0, y: 0 })));
    let ended = world(2, Vec::from([reaching(across, 1), cell(CellKind::Solid)])).unwrap();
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
        content: content(),
        enemies: Vec::new(),
    };
    let looped = saved(Vec::from([reaching(across, 1), reaching(across, -1)]));
    assert_eq!(
        MovementWorld::try_from(looped).err(),
        Some(WorldFault::StandInLoop(Pair { x: 0, y: 0 })),
        "the looped world must be refused"
    );
    let ended = saved(Vec::from([reaching(across, 1), cell(CellKind::Solid)]));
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

fn answers(world: &MovementWorld, span: Span) -> Vec<Result<Block, MotionRefusal>> {
    let room = world.room();
    (0..usize::from(span.length.get()))
        .map(|number| room.span_cell(span, number).map(|answer| answer.block))
        .collect()
}

#[test]
fn a_span_past_a_rows_end_reads_the_next_rows_and_past_the_cells_is_refused() {
    let world = world(
        2,
        Vec::from([
            cell(CellKind::Air),
            cell(CellKind::Air),
            cell(CellKind::Solid),
            cell(CellKind::Air),
        ]),
    )
    .unwrap();
    let across = span(1, 0, types::SpanWay::Right, 2);
    assert_eq!(answers(&world, across), [Ok(Block::Air), Ok(Block::Solid)]);
    let down = span(0, 1, types::SpanWay::Down, 2);
    assert_eq!(
        answers(&world, down),
        [Ok(Block::Solid), Err(MotionRefusal::Outside)]
    );
    assert_eq!(
        world.room().span_cell(down, 0).unwrap(),
        types::SpanCell {
            cell: Pair { x: 0, y: 1 },
            block: Block::Solid
        }
    );
}

#[test]
fn a_touch_of_an_answered_cell_is_refused() {
    let bomb_block = CellKind::Reacting(ReactingKind {
        reacts_to: ReactsTo::Bombs,
        body: ReactingBody::Block,
    });
    let world = world(1, Vec::from([cell(bomb_block)])).unwrap();
    let at = Pair { x: 0, y: 0 };
    assert_eq!(world.one(at), Ok(Block::Answered));
    assert_eq!(
        world.room().lets_through(at, types::Way::Look),
        Err(MotionRefusal::MissingTouchAnswer(at))
    );
}
