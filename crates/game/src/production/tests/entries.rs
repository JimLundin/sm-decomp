use super::super::*;
use crate::state::owned::OwnedState;
use core::num::Wrapping;
use types::Pair;

#[test]
fn camera_and_appearance_complete_state_pins_hold() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::CameraPin>(),
        Ok(())
    );
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::AppearancePin>(),
        Ok(())
    );
}

fn blocks() -> Production {
    let state = world_blocks::State {
        cells: world_blocks::RoomCells::new(1, vec![super::cell(types::room_cell::CellKind::Air)])
            .unwrap(),
        places: world_blocks::Places::default(),
        screens: super::screens(),
    };
    Production::admit(
        ProductionSeed::Blocks(Box::new(state)),
        ProductionContent::Blocks(Box::new(super::content(world_blocks::SlopeShape::Square(
            [[true; 2]; 2],
        )))),
        ProductionRules::Blocks(Box::default()),
    )
    .unwrap()
}

#[test]
fn block_start_rolls_back_prior_placement_and_reports_missing_complete_codec() {
    let mut production = blocks();
    let before = production.state().clone();
    let outside = Pair { x: 1, y: 0 };
    let placements = [
        world_blocks::Placement::OtherPart,
        world_blocks::Placement::Scroll {
            cell: outside,
            changes: Vec::new(),
        },
    ];
    let screens = world_blocks::ScreensAtStart::Preset {
        size: world_blocks::ScreensSize::new(1, 1).unwrap(),
        own: vec![types::ScreenKind::Open],
    };
    assert_eq!(
        production.advance(AdvanceInput::Blocks(BlocksInput::StartRoom {
            screens: &screens,
            placements: &placements
        })),
        Err(ProductionFault::Blocks(
            world_blocks::Refused::OutsideTheRoom(outside)
        ))
    );
    assert_eq!(production.state(), &before);
    assert_eq!(
        production.save(),
        Err(SaveFault::Unsupported(Scope::Blocks))
    );
    assert_eq!(
        production.advance(AdvanceInput::Blocks(BlocksInput::StartRoom {
            screens: &screens,
            placements: &[world_blocks::Placement::OtherPart]
        })),
        Ok(ProductionOutputs::Blocks(BlocksOutputs::RoomStarted))
    );
    let OwnedState::Blocks(state) = production.state() else {
        panic!("blocks scope")
    };
    assert_eq!(
        state
            .places
            .0
            .iter()
            .filter(|place| **place == world_blocks::Place::OtherPart)
            .count(),
        1
    );
}

fn camera_at(x: u16) -> world_camera::Camera {
    let at = Pair {
        x: types::px(Wrapping(x)),
        y: types::px(Wrapping(0)),
    };
    world_camera::Camera::initialise(
        world_camera::ViewPosition(at),
        world_camera::RememberedPosition(at),
    )
}

fn block_frame(
    production: &mut Production,
    camera: &world_camera::Camera,
    others: &world_blocks::OtherParts,
) -> Result<ProductionOutputs, ProductionFault> {
    production.advance(AdvanceInput::Blocks(BlocksInput::Frame {
        requests: &[],
        moving: types::Set::default(),
        run: world_blocks::Run::Runs,
        camera,
        others,
    }))
}

#[test]
fn block_frame_draws_against_the_cameras_view_and_refuses_one_left_of_the_room() {
    let mut production = blocks();
    let screens = world_blocks::ScreensAtStart::Preset {
        size: world_blocks::ScreensSize::new(1, 1).unwrap(),
        own: vec![types::ScreenKind::Open],
    };
    production
        .advance(AdvanceInput::Blocks(BlocksInput::StartRoom {
            screens: &screens,
            placements: &[world_blocks::Placement::OtherPart],
        }))
        .unwrap();
    let OwnedState::Blocks(state) = production.state() else {
        panic!("blocks scope")
    };
    let place = state
        .places
        .0
        .iter()
        .position(|place| *place == world_blocks::Place::OtherPart)
        .and_then(world_blocks::PlaceNumber::new)
        .unwrap();
    let line = world_blocks::Line {
        first: Pair { x: 0, y: 0 },
        direction: world_blocks::Direction::Across,
        looks: vec![types::Look::default()],
    };
    let others = world_blocks::OtherParts {
        transfers_before: 0,
        draws: vec![world_blocks::OtherDraw {
            place,
            transfers: 0,
            lines: vec![line.clone()],
        }],
    };
    let drawn = |outputs| match outputs {
        Ok(ProductionOutputs::Blocks(BlocksOutputs::Frame(report))) => report.drawn,
        other => panic!("blocks frame: {other:?}"),
    };
    assert_eq!(
        drawn(block_frame(&mut production, &camera_at(0), &others)),
        vec![line]
    );
    assert_eq!(
        drawn(block_frame(&mut production, &camera_at(256), &others)),
        Vec::new()
    );
    let before = production.state().clone();
    assert_eq!(
        block_frame(&mut production, &camera_at(0xFFF0), &others),
        Err(ProductionFault::Unsupported(Unsupported::BlocksView))
    );
    assert_eq!(production.state(), &before);
}

#[test]
fn block_frame_refuses_draws_at_a_place_no_other_part_holds_and_changes_nothing() {
    let mut production = blocks();
    let place = world_blocks::PlaceNumber::new(0).unwrap();
    let draw = world_blocks::OtherDraw {
        place,
        transfers: 0,
        lines: Vec::new(),
    };
    let others = world_blocks::OtherParts {
        transfers_before: 0,
        draws: vec![draw],
    };
    let before = production.state().clone();
    assert_eq!(
        block_frame(&mut production, &camera_at(0), &others),
        Err(ProductionFault::Blocks(
            world_blocks::Refused::DrawAtPlaceNotHeld(place)
        ))
    );
    assert_eq!(production.state(), &before);
}

#[test]
fn progress_carries_ordered_world_reports_without_a_partial_save() {
    let mut production = Production::admit(
        ProductionSeed::Progress(Box::default()),
        ProductionContent::Progress,
        ProductionRules::Progress(run_progress::Rules::default()),
    )
    .unwrap();
    for reports in [
        &[run_progress::Report::ZebetiteDestroyed][..],
        &[run_progress::Report::ZebetiteDestroyed][..],
    ] {
        assert_eq!(
            production.advance(AdvanceInput::Progress(reports)),
            Ok(ProductionOutputs::Progress)
        );
    }
    let OwnedState::Progress(state) = production.state() else {
        panic!("progress scope")
    };
    assert_eq!(state.zebetites, Wrapping(2));
    assert_eq!(
        production.save(),
        Err(SaveFault::Unsupported(Scope::Progress))
    );
}

#[test]
fn passage_carries_the_complete_scene_without_inventing_work_completion() {
    let scene = world_doors::Scene {
        her: Pair {
            x: Wrapping(123),
            y: Wrapping(456),
        },
        seen: Pair {
            x: Wrapping(111),
            y: Wrapping(222),
        },
        camera: Pair {
            x: Wrapping(333),
            y: Wrapping(444),
        },
        palette: world_doors::Palette {
            screen: [types::Colour::BLACK; world_doors::COLOURS],
            goal: [types::Colour::from_channels([1, 2, 3]); world_doors::COLOURS],
        },
    };
    let mut production = Production::admit(
        ProductionSeed::Doors(Box::new(PassageState {
            doors: world_doors::Doors::Play,
            scene,
        })),
        ProductionContent::Doors,
        ProductionRules::Doors(world_doors::Rules::default()),
    )
    .unwrap();
    let mut inputs = world_doors::Inputs {
        play: world_doors::FrameOfPlay {
            reached: &[types::Touch {
                cell: types::Cell { x: 1, y: 2 },
                way: types::Way::Look,
            }],
            door_cells: &[world_doors::DoorCell {
                cell: types::Cell { x: 1, y: 2 },
                leads: world_doors::Leads::Doorway {
                    doorway: types::DoorwayId(7),
                    items_dark: false,
                },
            }],
            here_dark: false,
        },
        turn_ready: false,
        publishes: false,
        sounds_sent: false,
        music_ready: false,
        timer_running: false,
        doorway: None,
        groups: [world_doors::ColourGroup::Other; world_doors::COLOURS],
    };
    let ProductionOutputs::Doors(first) = production.advance(AdvanceInput::Doors(&inputs)).unwrap()
    else {
        panic!("passage output")
    };
    assert!(!first.report.passing);
    assert_eq!(first.scene, scene);
    inputs.play.reached = &[];
    let ProductionOutputs::Doors(next) = production.advance(AdvanceInput::Doors(&inputs)).unwrap()
    else {
        panic!("passage output")
    };
    assert!(next.report.passing);
    assert_eq!(next.report.finishing, world_doors::Finishing::Overrun);
    assert_eq!(next.scene, scene);
    assert_eq!(next.doors, first.doors);
    assert_eq!(production.save(), Err(SaveFault::Unsupported(Scope::Doors)));
    let before = production.state().clone();
    assert_eq!(
        production.advance(AdvanceInput::Missing(Scope::Doors)),
        Err(ProductionFault::Unsupported(Unsupported::MissingInput(
            Scope::Doors
        )))
    );
    assert_eq!(production.state(), &before);
}
