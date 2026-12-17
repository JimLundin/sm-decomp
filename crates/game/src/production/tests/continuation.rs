use super::super::*;

use core::num::Wrapping;
use types::Pair;

#[test]
fn selected_camera_requires_state_at_admission() {
    let rules = Rules::default();
    assert_eq!(
        Production::admit_world(
            State::default(),
            Selection::from_fn(|system| system == System::Camera),
            Content::default(),
            rules,
        ),
        Err(AdmissionFault::MissingSystemState(System::Camera)),
    );
}

fn camera_seed() -> camera::Camera {
    let position = Pair {
        x: Wrapping(128 * 65536),
        y: Wrapping(128 * 65536),
    };
    camera::Camera::restore(
        camera::ViewPosition(Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        }),
        camera::RememberedPosition(position),
        camera::VerticalFraction(0xBEEF),
        camera::LeadSetting::Ahead,
    )
}

#[test]
fn camera_checkpoint_refuses_changed_unselected_movement_content() {
    let rules = Rules::default();
    let production = Production::admit_world(
        State {
            camera: Some(camera_seed()),
            ..State::default()
        },
        Selection::from_fn(|system| system == System::Camera),
        Content {
            movement: Some(Box::new(super::movement_content(Wrapping(5)))),
            ..Content::default()
        },
        rules.clone(),
    )
    .unwrap();
    let different = ProductionContent::Systems(Box::new(Content {
        movement: Some(Box::new(super::movement_content(Wrapping(6)))),
        ..Content::default()
    }));

    assert_eq!(
        Production::restore(
            &production.save().unwrap(),
            different,
            ProductionRules::Systems(Box::new(rules)),
        ),
        Err(AdmissionFault::ContentChanged)
    );
}

fn camera_room() -> camera::Room {
    camera::Room::new(
        vec![types::ScreenKind::Open; 4],
        Pair { x: 2, y: 2 },
        camera::Heights {
            while_not_rising: Wrapping(112),
            while_rising: Wrapping(128),
        },
    )
    .unwrap()
}

fn stopped_camera<'a>(camera: &camera::Camera, room: &'a camera::Room) -> camera::Frame<'a> {
    camera::Frame {
        samus: camera::Samus {
            position: Pair {
                y: Wrapping((128 * 65536) + 0x8000),
                ..camera.seen()
            },
            facing: types::Facing::Right,
            motion: camera::Motion::Runs(camera::MotionOutputs {
                placed: None,
                turns: camera::TurnsRound::default(),
                leap: camera::Travel::WithFacing,
                ascent: camera::Ascent::NotRising,
            }),
        },
        room,
        lead: camera::LeadChanges::NONE,
        time: camera::CameraTime::Stopped,
    }
}

#[test]
fn stopped_camera_carries_fractional_receipt_through_checkpoint() {
    let camera = camera_seed();
    let content = Content::default();
    let rules = Rules::default();
    let mut production = Production::admit_world(
        State {
            camera: Some(camera),
            ..State::default()
        },
        Selection::from_fn(|system| system == System::Camera),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let room = camera_room();
    let mut frame = stopped_camera(&camera, &room);
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(AdvanceInput::Systems(FrameInput::default())),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Camera)
        )),
    );
    assert_eq!(production.save().unwrap(), saved);
    production.advance(camera_frame(&frame)).unwrap();
    let first = production.world().unwrap().camera.unwrap();
    assert_eq!(first.position(), camera.position());
    assert_eq!(first.vertical_fraction(), camera::VerticalFraction(0x8000));
    assert_eq!(first.seen(), frame.samus.position);
    let mut restored = Production::restore(
        &production.save().unwrap(),
        ProductionContent::Systems(Box::new(content)),
        ProductionRules::Systems(Box::new(rules)),
    )
    .unwrap();
    frame.samus.position.y = Wrapping((128 * 65536) + 0xC000);
    let expected = production.advance(camera_frame(&frame)).unwrap();
    assert_eq!(restored.advance(camera_frame(&frame)), Ok(expected));
    assert_eq!(restored.world(), production.world());
    let held = restored.world().unwrap().camera.unwrap();
    assert_eq!(held.vertical_fraction(), camera::VerticalFraction(0x4000));
}

fn camera_frame<'a>(frame: &'a camera::Frame<'a>) -> AdvanceInput<'a> {
    AdvanceInput::Systems(FrameInput {
        borrowed: Borrowed {
            camera: Some(frame),
            ..Borrowed::default()
        },
    })
}

fn appearance_frame(frame: &player::appearance::AppearanceFrame) -> AdvanceInput<'_> {
    AdvanceInput::Systems(FrameInput {
        borrowed: Borrowed {
            appearance: Some(frame),
            ..Borrowed::default()
        },
    })
}

fn animation() -> (
    Production,
    ProductionContent,
    ProductionRules,
    player::appearance::AppearanceFrame,
) {
    use player::appearance as animation;
    let figure = animation::Figure {
        pose: super::fixtures::samus().pose,
        sprite: player::pose::Sprite::Plain,
    };
    let content = ProductionContent::Systems(Box::new(Content {
        appearance: Some(Box::new(
            AppearanceContent::new(
                vec![FigureClip {
                    figure,
                    clip: animation::Clip {
                        instructions: vec![
                            animation::Instruction::Show(animation::Hold::new(4).unwrap()),
                            animation::Instruction::Show(animation::Hold::new(6).unwrap()),
                        ],
                        kick: None,
                        fast_fall: None,
                        rising: None,
                        contacts: std::collections::BTreeSet::new(),
                    },
                }],
                animation::Paces {
                    plain: animation::Pace(Vec::new()),
                    boosted: enum_map::EnumMap::from_fn(|_| animation::Pace(Vec::new())),
                },
                crate::production::pulse_colours(
                    &data::assets::samus::palettes::SamusPalettes::default(),
                ),
            )
            .unwrap(),
        )),
        ..Content::default()
    }));
    let rules = ProductionRules::Systems(Box::default());
    let state = animation::AppearanceState {
        animation: animation::Animation {
            playhead: animation::Playhead {
                step: animation::Step::FIRST,
                time_left: animation::Frames(3),
            },
            stage: player::appearance::BoostStage::Stage0,
            laps_left: animation::LapsLeft::WithoutBooster,
        },
        kept_action: player::pose::Action::Spinning,
        ..animation::AppearanceState::initialized(types::WholeEnergy::new(99).unwrap())
    };
    let production = Production::admit(
        OwnedState::Systems {
            world: Box::new(State {
                appearance: Some(state),
                ..State::default()
            }),
            selection: Selection::from_fn(|system| system == System::Appearance),
        },
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let inputs = animation::Inputs {
        figure,
        figure_after: figure,
        moves: types::Set::default(),
        dash: animation::Dash::Off,
        run_held: animation::ButtonHold::Released,
        heading_down: animation::DrawVerticalHeading::Down,
        vertical_speed: Wrapping(0),
        energy: types::WholeEnergy::new(99).unwrap(),
        items: types::Set::default(),
        liquid: animation::Liquid::NONE,
        sounds_waiting: animation::SoundsWaiting::new(0).unwrap(),
        activities: types::Set::default(),
        shoot_held: animation::ButtonHold::Released,
        charge: animation::Charge::new(0).unwrap(),
    };
    let mut parts = types::Set::default();
    parts[animation::FramePart::Movement] = true;
    let frame = animation::AppearanceFrame {
        inputs,
        parts,
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        palette: animation::PaletteOpportunity::Absent,
    };
    (production, content, rules, frame)
}

#[test]
fn animation_carries_hold_through_restore_and_missing_clip_refuses_without_advancing() {
    let (mut production, content, rules, frame) = animation();
    let Ok(ProductionOutputs::Systems(bus)) = production.advance(appearance_frame(&frame)) else {
        panic!("appearance outputs")
    };
    assert_eq!(bus.appearance.unwrap().sounds, Vec::new());
    let saved = production.save().unwrap();
    let held = production.world().unwrap().appearance.unwrap();
    assert_eq!(
        held.animation.playhead.time_left,
        player::appearance::Frames(2)
    );
    let mut absent = frame.clone();
    absent.inputs.figure_after.sprite = player::pose::Sprite::ScrewAttack;
    assert_eq!(
        production.advance(appearance_frame(&absent)),
        Err(ProductionFault::Appearance(ClipFault::Missing(
            absent.inputs.figure_after
        )))
    );
    assert_eq!(production.save().unwrap(), saved);
    let mut restored = Production::restore(&saved, content, rules).unwrap();
    for _ in 0..2 {
        let expected = production.advance(appearance_frame(&frame)).unwrap();
        assert_eq!(restored.advance(appearance_frame(&frame)), Ok(expected));
    }
    assert_eq!(restored.state(), production.state());
    let held = restored.world().unwrap().appearance.unwrap();
    assert_eq!(
        held.animation.playhead.step,
        player::appearance::Step::SECOND
    );
    assert_eq!(
        held.animation.playhead.time_left,
        player::appearance::Frames(6)
    );
    assert_eq!(held.kept_action, player::pose::Action::Spinning);
}

#[test]
fn selected_systems_commit_together_after_the_later_input_arrives() {
    let (appearance, content, _, frame) = animation();
    let ProductionContent::Systems(content) = content else {
        panic!("appearance content")
    };
    let camera = camera_seed();
    let mut production = Production::admit_world(
        State {
            camera: Some(camera),
            progress: Some(session::progress::Progress::default()),
            ..appearance.world().unwrap().clone()
        },
        Selection::from_fn(|system| {
            matches!(
                system,
                System::Appearance | System::Camera | System::Progress
            )
        }),
        *content,
        Rules::default(),
    )
    .unwrap();
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(appearance_frame(&frame)),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Camera)
        )),
    );
    assert_eq!(production.save().unwrap(), saved);

    let room = camera_room();
    let camera_frame = stopped_camera(&camera, &room);
    let borrowed = Borrowed {
        appearance: Some(&frame),
        camera: Some(&camera_frame),
        ..Borrowed::default()
    };
    assert_eq!(
        production.advance(AdvanceInput::Systems(FrameInput { borrowed })),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Progress)
        )),
    );
    assert_eq!(production.save().unwrap(), saved);

    let reports = [session::progress::Report::ZebetiteDestroyed];
    let ProductionOutputs::Systems(bus) = production
        .advance(AdvanceInput::Systems(FrameInput {
            borrowed: Borrowed {
                progress: Some(&reports),
                ..borrowed
            },
        }))
        .unwrap()
    else {
        panic!("selected system publications")
    };
    assert!(bus.appearance.is_some());
    assert_eq!(bus.progress, Some(session::progress::Asked::Nothing));
    let world = production.world().unwrap();
    assert_eq!(world.progress.as_ref().unwrap().zebetites.get(), 1);
    assert_eq!(
        world.camera.unwrap().vertical_fraction(),
        camera::VerticalFraction(0x8000)
    );
    assert_eq!(
        world.appearance.unwrap().animation.playhead.time_left,
        player::appearance::Frames(2)
    );
}
