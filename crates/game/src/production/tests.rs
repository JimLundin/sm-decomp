use super::{
    AdmissionFault, AdvanceInput, Arc, Content, FrameInput, MovementContent, MovementFrame,
    MovementInputs, Production, ProductionContent, ProductionFault, ProductionRules, Rules,
    Selection, State, System, Unsupported, movement, played, world,
};
use data::assets::samus::PoseContent;
use flow::modes::OpeningMusicState;

use core::num::Wrapping;
use player::pose::Sprite;
use types::{Pair, Set};

mod audio_checkpoint;
mod continuation;
mod entries;
pub(super) mod fixtures;
mod intro_checkpoint;
mod playback;
mod weapons;

impl super::SceneOutputs {
    pub(crate) fn played(self) -> Option<Box<super::RoomOutput>> {
        let Self::Played(output) = self else {
            return None;
        };
        Some(output)
    }

    fn playback(self) -> Option<super::playback::CutReport> {
        let Self::Playback(report) = self else {
            return None;
        };
        Some(report)
    }
}

impl super::ProjectileOutputs {
    fn contact(self) -> Option<super::weapons::WeaponsOutputs> {
        let Self::Contact(output) = self else {
            return None;
        };
        Some(output)
    }

    fn intro_missiles(self) -> Option<Box<super::intro_missile_scope::Output>> {
        let Self::IntroMissiles(report) = self else {
            return None;
        };
        Some(report)
    }
}

impl crate::ModeState<OpeningMusicState> {
    pub(crate) fn played(&self) -> Option<&played::State> {
        let Self::Played(room) = self else {
            return None;
        };
        Some(room)
    }

    fn intro_missiles(&self) -> Option<&super::intro_missile_scope::State> {
        let Self::Intro(crate::IntroState::Missiles(held)) = self else {
            return None;
        };
        Some(held)
    }
}

pub(crate) struct MovementFixture {
    pub(crate) production: Production,
    pub(crate) content: ProductionContent,
    pub(crate) rules: ProductionRules,
}

pub(crate) fn movement() -> MovementFixture {
    let content = Content {
        movement: Some(Box::new(movement_content(Wrapping(5)))),
        ..Content::default()
    };
    let rules = ProductionRules::default();
    let production = Production::admit(
        movement_seed(fixtures::samus()),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    MovementFixture {
        production,
        content,
        rules,
    }
}

fn movement_content(width: types::Px) -> MovementContent {
    MovementContent::new(
        data::assets::samus::map::MAP
            .iter()
            .map(|entry| PoseContent {
                pose: entry.key,
                radius: Pair {
                    x: width,
                    y: Wrapping(21),
                },
                cannon_heading: None,
            })
            .collect(),
    )
    .unwrap()
}

fn movement_seed(samus: player::movement::Samus) -> (Box<State<OpeningMusicState>>, Selection) {
    (
        Box::new(State {
            movement: Some(samus),
            ..State::default()
        }),
        types::set_of([System::Movement]),
    )
}

pub(super) fn movement_frame(
    inputs: MovementInputs,
    world: &world::MovementWorld,
) -> AdvanceInput<'_> {
    MovementFrame { inputs, world }.into()
}

pub(super) fn stimuli() -> MovementInputs {
    MovementInputs {
        sprite_before_movement: Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: types::Buttons::default(),
        pressed: types::Buttons::default(),
        items: Set::default(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        elevator: player::movement::ElevatorMotion::Held,
        parity: types::Parity::Even,
        animation_ends: None,
    }
}

pub(super) fn empty_world() -> world::MovementWorld {
    terrain(
        32,
        Vec::from_iter(std::iter::repeat_n(
            types::room_cell::CellKind::Air,
            32 * 32,
        )),
    )
}

pub(super) fn cell(kind: types::room_cell::CellKind) -> types::room_cell::RoomCell {
    use types::room_cell::{
        CellKind, DoorMark, DoorPlace, Inside, Mark, MarkMeaning, ReactingMark, RoomMarkFlag,
        SlopeMark, TerrainGeometry,
    };
    let mark = match kind {
        CellKind::Door => Some(Mark::Door(DoorMark {
            door: DoorPlace(0),
            flag: RoomMarkFlag::Clear,
        })),
        CellKind::Slope => Some(Mark::Slope(SlopeMark {
            geometry: TerrainGeometry::Quarters([
                [types::Quarter::Solid, types::Quarter::Solid],
                [types::Quarter::Solid, types::Quarter::Solid],
            ]),
            flag: RoomMarkFlag::Clear,
        })),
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

pub(super) fn content() -> tilemap::RoomContent {
    crate::content::loader::exits(Vec::from([tilemap::DoorExit {
        key: types::room_cell::DoorPlace(0),
        exit: tilemap::DoorLeads::ToAnotherRoom(types::DoorwayId(0)),
    }]))
    .unwrap()
}

pub(super) fn terrain(width: u8, kinds: Vec<types::room_cell::CellKind>) -> world::MovementWorld {
    world::MovementWorld::new(terrain_cells(width, kinds), content(), Vec::new()).unwrap()
}

pub(super) fn terrain_cells(
    width: u8,
    kinds: Vec<types::room_cell::CellKind>,
) -> tilemap::RoomCells {
    tilemap::RoomCells::new(width, kinds.into_iter().map(cell).collect()).unwrap()
}

#[test]
fn carried_movement_and_restored_continuation_preserve_accumulated_fall() {
    let MovementFixture {
        production: mut carried,
        content,
        rules,
    } = movement();
    let world = empty_world();
    let frame = || movement_frame(stimuli(), &world);
    let first = carried.advance(frame()).unwrap();
    let after_first = carried.world().movement.as_ref().unwrap();
    let first_y = after_first.position.y;
    assert_eq!(first_y, fixtures::samus().position.y);
    assert_eq!(after_first.vertical.speed, Wrapping(0x1C00));
    let mut restored = Production::restore(&carried.save().unwrap(), content, rules).unwrap();
    assert_eq!(restored.state(), carried.state());
    let second = carried.advance(frame()).unwrap();
    let continued = restored.advance(frame()).unwrap();
    assert_eq!(second, continued);
    assert_eq!(carried.state(), restored.state());
    let after_second = carried.world().movement.as_ref().unwrap();
    assert_eq!(after_second.position.y, types::fixed(Wrapping(100), 0x1C00));
    assert_ne!(first, second);
}

#[test]
fn unknown_movement_pose_refuses_without_committing() {
    let MovementFixture {
        mut production,
        content,
        ..
    } = movement();
    let world = &mut production.state;
    let samus = world.movement.as_mut().unwrap();
    samus.face(types::Facing::Screen);
    let missing = samus.pose;
    assert_eq!(
        content.movement.as_ref().unwrap().radius(missing),
        None,
        "content.movement.as_ref().unwrap().radius(missing) must be None"
    );
    let before = production.clone();
    let saved = production.save().unwrap();
    for elevator in [
        player::movement::ElevatorMotion::Held,
        player::movement::ElevatorMotion::Moving,
    ] {
        assert_eq!(
            production.advance(movement_frame(
                MovementInputs {
                    elevator,
                    ..stimuli()
                },
                &empty_world()
            )),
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
    let MovementFixture { content, rules, .. } = movement();
    let base = fixtures::samus();
    let samus = player::movement::Samus {
        pose: data::assets::samus::map::MAP
            .iter()
            .find(|entry| entry.key.facing == types::Facing::Screen)
            .unwrap()
            .key,
        ..base
    };
    let mut production = Production::admit(movement_seed(samus), content, rules).unwrap();
    let before = production.clone();
    assert_eq!(
        production.advance(movement_frame(
            MovementInputs {
                elevator: player::movement::ElevatorMotion::Moving,
                ..stimuli()
            },
            &empty_world()
        )),
        Err(ProductionFault::Unsupported(Unsupported::ElevatorBody)),
    );
    assert_eq!(production, before);
}

#[test]
fn missing_input_leaves_movement_and_checkpoint_unchanged() {
    let MovementFixture { mut production, .. } = movement();
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(FrameInput::default()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Movement)
        ))
    );
    assert_eq!(production.save().unwrap(), saved);
}

fn refuse_foreign_context(production: &Production, content: &Content, rules: &Rules) {
    assert_eq!(
        Production::restore(
            &production.save().unwrap(),
            fixtures::audio_system_content(fixtures::audio_content(),),
            rules.clone()
        ),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(
            &production.save().unwrap(),
            content.clone(),
            Rules {
                front_end: Some(played::front_end::Rules::REFERENCE),
                ..Rules::default()
            }
        ),
        Err(AdmissionFault::RulesChanged)
    );
}

fn truncated(saved: super::SavedProduction) -> super::SavedProduction {
    let mut bytes = saved.state.into_vec();
    let _ = bytes.pop();
    super::SavedProduction {
        state: canonical::CheckpointBytes::from_raw(bytes),
        ..saved
    }
}

fn shifted_content() -> Content {
    let MovementFixture { content, .. } = movement();
    Content {
        movement: Some(Box::new(movement_content(Wrapping(6)))),
        ..content
    }
}

fn shifted_rules() -> Rules {
    let MovementFixture { rules, .. } = movement();
    let camera = rules.camera;
    Rules {
        camera: ::camera::Rules {
            extra: camera.extra + Wrapping(1),
            ..camera
        },
        ..rules
    }
}

#[test]
fn restore_refuses_other_rules_content_and_incomplete_state() {
    let MovementFixture {
        production,
        content,
        rules,
    } = movement();
    refuse_foreign_context(&production, &content, &rules);
    let corrupted = truncated(production.save().unwrap());
    let changed_content = shifted_content();
    let changed_rules = shifted_rules();
    let different = Production::admit(
        movement_seed(fixtures::samus()),
        changed_content.clone(),
        changed_rules.clone(),
    )
    .unwrap();
    assert_eq!(
        different.restore_from(&corrupted),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(&corrupted, changed_content, changed_rules.clone()),
        Err(AdmissionFault::ContentChanged)
    );
    assert_eq!(
        Production::restore(&corrupted, content.clone(), changed_rules),
        Err(AdmissionFault::RulesChanged)
    );
    assert_eq!(
        Production::restore(&corrupted, content, rules),
        Err(AdmissionFault::Checkpoint(
            canonical::DecodeError::UnexpectedEnd
        ))
    );
}

#[test]
fn restore_accepts_independently_admitted_equal_contexts() {
    let MovementFixture { production, .. } = movement();
    let MovementFixture {
        production: independent,
        content,
        rules,
    } = movement();
    let released = Arc::downgrade(&production.context);
    let saved = production.save().unwrap();
    drop(production);

    assert_eq!(released.upgrade(), None, "released.upgrade() must be None");
    assert_eq!(independent.restore_from(&saved), Ok(independent.clone()));
    assert_eq!(Production::restore(&saved, content, rules), Ok(independent));
}

#[test]
fn systems_checkpoint_keeps_owner_bytes_and_selection() {
    let MovementFixture { production, .. } = movement();
    let world = production.state();
    let selection = production.selection;
    let saved = production.save().unwrap();

    assert_eq!(saved.state, canonical::try_to_bytes(world).unwrap());
    assert_eq!(saved.selection, selection);
}

fn pressed_frame(button: types::Buttons, world: &world::MovementWorld) -> AdvanceInput<'_> {
    movement_frame(
        MovementInputs {
            pad: button,
            pressed: button,
            ..stimuli()
        },
        world,
    )
}

fn dashing_down() -> player::movement::Samus {
    let base = fixtures::samus();
    let player::movement::Samus { pose, run, .. } = base;
    player::movement::Samus {
        pose: player::pose::Pose {
            aim: player::pose::Aim::Down,
            ..pose
        },
        run: player::movement::Run {
            dash: Wrapping(65536),
            dashing: player::movement::Dashing::On,
            ..run
        },
        ..base
    }
}

#[test]
fn falling_pad_chart_cancels_the_dash_only_on_the_fallback() {
    let MovementFixture { content, rules, .. } = movement();
    let seed = dashing_down();
    let world = empty_world();
    let current_world = &world;

    for (button, aim, dash, dashing) in [
        (
            types::Buttons::default(),
            player::pose::Aim::Down,
            types::ZERO,
            player::movement::Dashing::Off,
        ),
        (
            types::button::UP,
            player::pose::Aim::Up,
            seed.run.dash,
            player::movement::Dashing::On,
        ),
    ] {
        let mut production =
            Production::admit(movement_seed(seed), content.clone(), rules.clone()).unwrap();
        let outputs = production
            .advance(pressed_frame(button, current_world))
            .unwrap();
        let after = production.world().movement.as_ref().unwrap();
        let movement = outputs.movement.unwrap();
        let seeded = seed.pose;
        assert_eq!(after.pose, player::pose::Pose { aim, ..seeded });
        assert_eq!(after.run.dash, dash);
        assert_eq!(after.run.dashing, dashing);
        assert_eq!(
            movement.dash.lost,
            match dashing {
                player::movement::Dashing::Off => player::appearance::DashEnd::Lost,
                player::movement::Dashing::On => player::appearance::DashEnd::Kept,
            }
        );
    }
}

pub(super) fn screens() -> tilemap::Screens {
    tilemap::Screens {
        size: tilemap::ScreensSize::new(1, 1).unwrap(),
        kinds: std::array::repeat(types::ScreenKind::Closed),
    }
}

#[test]
fn the_rooms_refusal_reaches_the_caller_and_leaves_her_state() {
    let MovementFixture { mut production, .. } = movement();
    let before = production.clone();
    let world = terrain(
        32,
        Vec::from_iter(std::iter::repeat_n(types::room_cell::CellKind::Air, 32)),
    );
    let refused = production.advance(movement_frame(stimuli(), &world));
    let reason = match &refused {
        Err(ProductionFault::Movement(player::movement::Unmoved::Refused(refusal))) => {
            Some(refusal.reason)
        }
        _ => None,
    };
    assert_eq!(
        reason,
        Some(tilemap::MotionRefusal::Outside),
        "a refused frame: {refused:?}"
    );
    assert_eq!(production, before);
}
