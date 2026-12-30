#[test]
fn a_cell_outside_the_populated_rectangle_is_the_intros_refusal_and_a_touch_is_samus_turns() {
    use tilemap::MotionRefusal;
    let refused = |reason| {
        super::super::Fault::Player(player::Unplayed::Refused(player::movement::Refused {
            question: player::movement::Question::Touch(types::Touch {
                cell: types::Cell { x: 1, y: 2 },
                way: types::Way::Look,
            }),
            reason,
        }))
    };
    assert_eq!(
        super::outside_room(refused(MotionRefusal::Outside)),
        super::Fault::OutsideRoom
    );
    assert_eq!(
        super::outside_room(refused(MotionRefusal::MissingTouchAnswer(types::Cell {
            x: 1,
            y: 2
        }))),
        super::Fault::Samus(refused(MotionRefusal::MissingTouchAnswer(types::Cell {
            x: 1,
            y: 2
        })))
    );
    assert_eq!(
        super::outside_room(super::super::Fault::Geometry),
        super::Fault::Samus(super::super::Fault::Geometry)
    );
}

fn fight_content() -> super::Content {
    use rooms::intro_rooms::state::{CollisionGrid, GridSize};
    use rooms::loader::FlashbackRooms;
    use types::Look;
    use types::room_cell::{CellKind, Mark, RoomCell, StandInWay};
    let room = CollisionGrid {
        size: GridSize {
            columns: 2,
            rows: 1,
        },
        cells: Vec::from([
            RoomCell {
                kind: CellKind::StandIn(StandInWay::Across),
                look: Look::default(),
                mark: Mark::Reach(1),
            },
            RoomCell {
                kind: CellKind::Solid,
                look: Look::default(),
                mark: Mark::Number(0),
            },
        ]),
    };
    super::Content {
        opened: FlashbackRooms {
            fight: room.clone(),
            discovery: room,
        },
        slopes: tilemap::SlopeShapes(std::collections::BTreeMap::new()),
    }
}

fn resting_actor() -> rooms::intro_rooms::state::IntroActor {
    use types::{Pair, ZERO};
    let position = Pair { x: ZERO, y: ZERO };
    rooms::intro_rooms::state::IntroActor {
        centre: position,
        previous: position,
        selection: None,
        pad: rooms::intro_rooms::state::DemoPad::NEUTRAL,
    }
}

#[test]
fn movement_uses_the_fight_rooms_opened_marks() {
    use types::{Block, Cell};
    let content = fight_content();
    let mut actor = resting_actor();
    let first = Cell { x: 0, y: 0 };

    let before_opening = super::world(content.opened.fight.clone(), &content.slopes).unwrap();
    assert_eq!(
        before_opening.one(first),
        Ok(Block::StandsFor(types::GridCell::new(1, 0)))
    );

    let opened = content.open(super::RoomStart::Fight, &mut actor).unwrap();
    assert_eq!(opened.one(first), Ok(Block::StandsFor(None)));

    let created_actor =
        super::Actor::created(&player::intro_entry::Creation { energy: 99 }).unwrap();
    let live = super::State {
        actor: created_actor,
        room: super::Room {
            grid: None,
            phase: Some(super::Phase::Played(super::RoomStart::Fight)),
            movement_world_cache: Some(opened),
        },
    };
    let saved = canonical::try_to_bytes(&live).unwrap();
    let mut restored: super::State<Box<projectiles::State>> =
        canonical::from_bytes(&saved).unwrap();
    assert_eq!(
        restored.room.movement_world_cache, None,
        "restored.room.movement_world_cache must be None"
    );
    restored.restore_movement(&content).unwrap();
    let restored_world = restored.room.movement_world_cache.as_ref().unwrap();
    assert_eq!(restored_world.one(first), Ok(Block::StandsFor(None)));
    assert_eq!(restored, live);

    seed_restores(live, content);
}

fn seed_restores(live: super::State<Box<projectiles::State>>, content: super::Content) {
    use crate::production::{Content, SceneContent, System};
    use crate::{IntroState, ModeState};
    let grid = content.opened.of(super::RoomStart::Fight).clone();
    let mut world = super::Scoped::seed(live.actor, grid, 5);
    let scoped = match &mut world.mode {
        Some(ModeState::Intro(IntroState::Rooms(scoped))) => Some(scoped),
        _ => None,
    }
    .expect("intro room state");
    scoped.room.opened(
        live.room
            .movement_world_cache
            .expect("the live room keeps its movement world"),
        super::RoomStart::Fight,
    );
    let selection = types::set_of([System::Scene]);
    let saved_world = canonical::try_to_bytes(&world).unwrap();
    let actual = crate::exact::checkpoint::restore_seed(
        &Content {
            scene: Some(SceneContent::IntroRooms(Box::new(content))),
            ..Content::default()
        },
        &saved_world,
        selection,
    );
    assert_eq!(actual.as_deref(), Ok(&world));
}

fn standing_left_with(radius: types::Radius) -> super::Actor<Box<projectiles::State>> {
    let created = super::Actor::created(&player::intro_entry::Creation { energy: 99 }).unwrap();
    let samus = created.samus;
    let movement = samus.movement;
    let turns = created.turns;
    super::Actor {
        samus: player::State {
            movement: player::movement::Samus {
                pose: super::STANDING_LEFT,
                ..movement
            },
            ..samus
        },
        turns: player::intro_turns::IntroTurnsState { radius, ..turns },
        ..created
    }
}

#[test]
fn a_locked_intro_turn_carries_its_radius_without_body_content() {
    use super::{ControlTurn, Fault, ItemControls, STANDING_LEFT, ScenePhase};
    use core::num::Wrapping;
    use types::{Pair, weapons::UpdateMode};

    let radius = Pair {
        x: Wrapping(5),
        y: Wrapping(21),
    };
    let mut actor = standing_left_with(radius);
    let content = super::super::MovementContent::unread();

    assert_eq!(
        actor.enter_turn(ScenePhase::BattleLocked, &content),
        Ok(ControlTurn {
            item_controls: ItemControls::Skipped,
            weapons: UpdateMode::ShotsOnly,
        })
    );
    assert_eq!(actor.turns.radius, radius);
    assert_eq!(
        actor.enter_turn(ScenePhase::Off, &content),
        Err(Fault::Samus(super::super::Fault::Player(
            player::Unplayed::Body(STANDING_LEFT)
        )))
    );
    assert_eq!(actor.turns.radius, radius);
}
