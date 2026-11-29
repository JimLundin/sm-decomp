#[test]
fn movement_state_shape_remains_pinned() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::MovementPin>(),
        Ok(())
    );
}

#[test]
fn colours_state_shape_remains_pinned() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::ColoursPin>(),
        Ok(())
    );
}

#[test]
fn station_explosion_state_shape_remains_pinned() {
    assert_eq!(
        canonical::model::pin_holds::<crate::production::played::explosion::ScenePin>(),
        Ok(())
    );
}

#[test]
fn audio_state_shape_remains_pinned() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::AudioPin>(),
        Ok(())
    );
}
use super::*;
use crate::state::owned::OwnedState;
use core::num::Wrapping;
use types::{Pair, Set, Sprite};

mod audio_checkpoint;
mod continuation;
mod entries;
pub(super) mod fixtures;
mod weapons;

pub(super) fn movement() -> (Production, ProductionContent, ProductionRules) {
    let content = ProductionContent::Movement(
        MovementContent::new(
            data::assets::samus::map::MAP
                .iter()
                .map(|entry| PoseContent {
                    pose: entry.key,
                    radius: Pair {
                        x: Wrapping(5),
                        y: Wrapping(21),
                    },
                    cannon_heading: None,
                })
                .collect(),
        )
        .unwrap(),
    );
    let rules = ProductionRules::Movement(samus_movement::Rules::default());
    let production = Production::admit(
        ProductionSeed::Movement(fixtures::samus()),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    (production, content, rules)
}

pub(super) fn stimuli() -> MovementInputs {
    MovementInputs {
        sprite_before_movement: Sprite::Plain,
        cinematic_active: false,
        pad: types::Buttons::default(),
        pressed: types::Buttons::default(),
        items: Set::default(),
        spin_turned_far: false,
        elevator_moving: false,
        parity: types::Parity::Even,
        animation_ends: None,
    }
}

pub(super) fn empty_world() -> world::MovementWorld {
    terrain(32, vec![types::room_cell::CellKind::Air; 32 * 32])
}

/// A test room's cell of `kind`: a door marked for door 0, a slope for shape 0, a stand-in
/// reaching 0, a reacting cell inert, any other numbered 0; picture 0.
pub(super) fn cell(kind: types::room_cell::CellKind) -> types::room_cell::RoomCell {
    use types::room_cell::{
        CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, ReactingMark, ShapeNumber,
        SlopeMark,
    };
    let mark = match kind {
        CellKind::Door => DoorPlace::new(0).map(|door| Mark::Door(DoorMark { door, flag: false })),
        CellKind::Slope => ShapeNumber::new(0).map(|shape| {
            Mark::Slope(SlopeMark {
                shape,
                flip: types::Flip::None,
                flag: false,
            })
        }),
        CellKind::StandIn(_) => Some(Mark::Reach(0)),
        CellKind::Reacting(_) => Some(Mark::Reacting(ReactingMark {
            number: 0,
            means: MarkMeaning::Inert,
            inside: Inside::HoldsNoPlace,
        })),
        CellKind::Air
        | CellKind::AirWithSpikes
        | CellKind::GrappleBlock
        | CellKind::PlainAir
        | CellKind::Solid
        | CellKind::Spikes => Some(Mark::Number(0)),
    };
    types::room_cell::RoomCell {
        kind,
        mark: mark.unwrap(),
        look: types::Look::default(),
    }
}

/// A test room's content: no reactions, every door leading to another room, and every slope
/// shape `slope`.
pub(super) fn content(slope: world_blocks::SlopeShape) -> world_blocks::RoomContent {
    world_blocks::RoomContent {
        reactions: std::collections::BTreeMap::new(),
        doors: vec![world_blocks::DoorLeads::ToAnotherRoom],
        slopes: world_blocks::SlopeShapes([slope; types::room_cell::SHAPE_COUNT]),
    }
}

/// A test room `width` cells across of `kinds`, row by row.
pub(super) fn terrain(
    width: u8,
    kinds: impl IntoIterator<Item = types::room_cell::CellKind>,
) -> world::MovementWorld {
    let cells = world_blocks::RoomCells::new(width, kinds.into_iter().map(cell).collect()).unwrap();
    world::MovementWorld::new(
        cells,
        content(world_blocks::SlopeShape::Square([[true; 2]; 2])),
        Vec::new(),
    )
    .unwrap()
}

#[test]
fn carried_movement_and_restored_continuation_preserve_accumulated_fall() {
    let (mut carried, content, rules) = movement();
    let world = empty_world();
    let world = world.whole();
    let first = carried
        .advance(AdvanceInput::Movement {
            inputs: stimuli(),
            world,
        })
        .unwrap();
    let OwnedState::Movement(after_first) = carried.state() else {
        panic!("movement scope");
    };
    let first_y = after_first.0.position.y;
    assert_eq!(first_y, fixtures::samus().position.y);
    assert!(after_first.0.vertical.speed.0 > 0);
    let mut restored = Production::restore(&carried.save().unwrap(), content, rules).unwrap();
    assert_eq!(restored.state(), carried.state());
    let second = carried
        .advance(AdvanceInput::Movement {
            inputs: stimuli(),
            world,
        })
        .unwrap();
    let continued = restored
        .advance(AdvanceInput::Movement {
            inputs: stimuli(),
            world,
        })
        .unwrap();
    assert_eq!(second, continued);
    assert_eq!(carried.state(), restored.state());
    let OwnedState::Movement(after_second) = carried.state() else {
        panic!("movement scope");
    };
    assert!(after_second.0.position.y.0 > first_y.0);
    assert_ne!(first, second);
}

#[test]
fn unknown_movement_pose_refuses_without_committing() {
    let (mut production, content, _) = movement();
    let OwnedState::Movement(samus) = &mut production.state else {
        panic!("movement scope");
    };
    // Model a running owner reaching a pose with no corresponding imported body.
    samus.0.pose.facing = types::Facing::Screen;
    let missing = samus.0.pose;
    let ProductionContent::Movement(content) = content else {
        panic!("movement content");
    };
    assert!(content.radius(missing).is_none());
    let before = production.clone();
    let saved = production.save().unwrap();
    for elevator_moving in [false, true] {
        assert_eq!(
            production.advance(AdvanceInput::Movement {
                inputs: MovementInputs {
                    elevator_moving,
                    ..stimuli()
                },
                world: empty_world().whole(),
            }),
            Err(ProductionFault::Unsupported(Unsupported::PoseContent(
                missing
            ))),
        );
        assert_eq!(production.state(), before.state());
        assert_eq!(production.save().unwrap(), saved);
    }
}

#[test]
fn admitted_screen_pose_still_refuses_a_moving_elevator() {
    let (_, content, rules) = movement();
    let mut samus = fixtures::samus();
    samus.pose = data::assets::samus::map::MAP
        .iter()
        .find(|entry| entry.key.facing == types::Facing::Screen)
        .unwrap()
        .key;
    let mut production =
        Production::admit(ProductionSeed::Movement(samus), content, rules).unwrap();
    let before = production.clone();
    assert_eq!(
        production.advance(AdvanceInput::Movement {
            inputs: MovementInputs {
                elevator_moving: true,
                ..stimuli()
            },
            world: empty_world().whole(),
        }),
        Err(ProductionFault::Unsupported(Unsupported::ElevatorBody)),
    );
    assert_eq!(production, before);
}

#[test]
fn wrong_scope_and_missing_input_leave_movement_and_checkpoint_unchanged() {
    let (mut production, _, _) = movement();
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(AdvanceInput::Audio {
            offers: &[],
            cadence: fixtures::silent_cadence(),
        }),
        Err(ProductionFault::WrongScope)
    );
    assert_eq!(
        production.advance(AdvanceInput::Missing(Scope::Movement)),
        Err(ProductionFault::Unsupported(Unsupported::MissingInput(
            Scope::Movement
        )))
    );
    assert_eq!(production.save().unwrap(), saved);
}

#[test]
fn restore_refuses_other_rules_content_and_previous_state_schema() {
    let (production, content, rules) = movement();
    assert_eq!(
        Production::restore(
            &production.save().unwrap(),
            ProductionContent::Audio(Box::new(fixtures::audio_content())),
            rules.clone()
        ),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(
            &production.save().unwrap(),
            content.clone(),
            ProductionRules::Audio
        ),
        Err(AdmissionFault::RulesChanged)
    );
    let mut corrupted = production.save().unwrap();
    corrupted.state[0] ^= 1;
    assert!(matches!(
        Production::restore(&corrupted, content, rules),
        Err(AdmissionFault::Checkpoint(
            canonical::DecodeError::SchemaMismatch { .. }
        ))
    ));
}

#[test]
fn playback_shape() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::PlaybackPin>(),
        Ok(())
    );
}

#[test]
fn falling_pad_chart_cancels_the_dash_only_on_the_fallback() {
    let (_, content, rules) = movement();
    let mut seed = fixtures::samus();
    seed.pose.aim = types::Aim::Down;
    seed.run.dash = Wrapping(65536);
    seed.run.dashing = samus_movement::Dashing::On;
    let world = empty_world();
    let world = world.whole();

    for (button, aim, dash, dashing) in [
        (
            types::Buttons::default(),
            types::Aim::Down,
            types::ZERO,
            samus_movement::Dashing::Off,
        ),
        (
            types::button::UP,
            types::Aim::Up,
            seed.run.dash,
            samus_movement::Dashing::On,
        ),
    ] {
        let mut production = Production::admit(
            ProductionSeed::Movement(seed),
            content.clone(),
            rules.clone(),
        )
        .unwrap();
        let outputs = production
            .advance(AdvanceInput::Movement {
                inputs: MovementInputs {
                    pad: button,
                    pressed: button,
                    ..stimuli()
                },
                world,
            })
            .unwrap();
        let OwnedState::Movement(after) = production.state() else {
            panic!("movement scope");
        };
        let ProductionOutputs::Movement(outputs) = outputs else {
            panic!("movement outputs");
        };
        assert_eq!(after.0.pose, types::Pose { aim, ..seed.pose });
        assert_eq!(after.0.run.dash, dash);
        assert_eq!(after.0.run.dashing, dashing);
        assert_eq!(outputs.dash_lost, dashing == samus_movement::Dashing::Off);
    }
}

/// A test room's screens: one, closed, and closed past it.
pub(super) fn screens() -> world_blocks::Screens {
    world_blocks::Screens {
        size: world_blocks::ScreensSize::new(1, 1).unwrap(),
        kinds: [types::ScreenKind::Closed; world_blocks::SCREEN_COUNT],
    }
}

#[test]
fn the_rooms_refusal_reaches_the_caller_and_leaves_her_state() {
    // She falls at (100, 100) px, in cell (6, 6): a room of one row of 32 cells holds none of
    // the cells her motion asks, and refuses them.
    let (mut production, _, _) = movement();
    let before = production.clone();
    let world = terrain(32, vec![types::room_cell::CellKind::Air; 32]);
    let refused = production.advance(AdvanceInput::Movement {
        inputs: stimuli(),
        world: world.whole(),
    });
    let Err(ProductionFault::Movement(samus_movement::Unmoved::Refused(refused))) = refused else {
        panic!("a refused frame: {refused:?}");
    };
    assert_eq!(refused.reason, world::Refusal::PastTheCells);
    assert_eq!(production, before);
}
