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
        ended.asking().block(Pair { x: 0, y: 0 }),
        Block::StandsFor(Some(Pair { x: 1, y: 0 }))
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

#[test]
fn a_cell_past_a_rows_end_is_the_next_rows_and_one_past_the_cells_is_unanswered() {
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
    let asking = world.asking();
    assert_eq!(asking.block(Pair { x: 2, y: 0 }), Block::Solid);
    assert_eq!(asking.unanswered(), None);
    asking.block(Pair { x: 0, y: 2 });
    asking.block(Pair { x: 1, y: 2 });
    assert_eq!(
        asking.unanswered(),
        Some(Unanswered::Outside(Pair { x: 0, y: 2 }))
    );
}

#[test]
fn a_touch_of_an_answered_cell_is_unanswered() {
    let bomb_block = CellKind::Reacting(ReactingKind {
        reacts_to: ReactsTo::Bombs,
        body: ReactingBody::Block,
    });
    let world = world(1, vec![cell(bomb_block)]).unwrap();
    let asking = world.asking();
    let at = Pair { x: 0, y: 0 };
    assert_eq!(asking.block(at), Block::Answered);
    assert!(!asking.lets_through(at, Way::Look));
    assert_eq!(asking.unanswered(), Some(Unanswered::Touch(at)));
}
