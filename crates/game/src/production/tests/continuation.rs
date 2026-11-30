use super::super::*;

use core::num::Wrapping;
use types::Pair;

#[test]
fn selected_camera_requires_state_at_admission() {
    let rules = Rules {
        camera: Some(CameraRules::new(world_camera::Rules::REFERENCE)),
        ..Rules::default()
    };
    assert_eq!(
        Production::admit_world(
            World::default(),
            Selection::from_fn(|system| system == System::Camera),
            Content::default(),
            rules,
        ),
        Err(AdmissionFault::MissingSystemState(System::Camera)),
    );
}

#[test]
fn stopped_camera_carries_fractional_receipt_through_checkpoint() {
    let position = Pair {
        x: Wrapping(128 * 65536),
        y: Wrapping(128 * 65536),
    };
    let camera = world_camera::Camera::restore(
        world_camera::ViewPosition(Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        }),
        world_camera::RememberedPosition(position),
        types::VerticalFraction(0xBEEF),
        world_camera::LeadSetting::Ahead,
        world_camera::Reading::default(),
    );
    let content = Content::default();
    let rules = Rules {
        camera: Some(CameraRules::new(world_camera::Rules::REFERENCE)),
        ..Rules::default()
    };
    let mut production = Production::admit_world(
        World {
            camera: Some(camera),
            ..World::default()
        },
        Selection::from_fn(|system| system == System::Camera),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let room = world_camera::Room::new(
        vec![types::ScreenKind::Open; 4],
        Pair { x: 2, y: 2 },
        world_camera::Heights {
            while_not_rising: Wrapping(112),
            while_rising: Wrapping(128),
        },
    )
    .unwrap();
    let mut frame = world_camera::Frame {
        samus: world_camera::Samus {
            position: Pair {
                y: Wrapping((128 * 65536) + 0x8000),
                ..position
            },
            facing: types::Facing::Right,
            motion: world_camera::Motion::Runs(world_camera::MotionOutputs {
                placed: None,
                turns: world_camera::TurnsRound {
                    skid: false,
                    moonwalk: false,
                    push: false,
                },
                leap: false,
                rising: false,
            }),
        },
        room: &room,
        lead: world_camera::LeadChanges::NONE,
        time_stopped: true,
    };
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
    assert_eq!(first.vertical_fraction(), types::VerticalFraction(0x8000));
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
    assert_eq!(held.vertical_fraction(), types::VerticalFraction(0x4000));
}

fn camera_frame<'a>(frame: &'a world_camera::Frame<'a>) -> AdvanceInput<'a> {
    AdvanceInput::Systems(FrameInput {
        borrowed: Borrowed {
            camera: Some(frame),
            ..Borrowed::default()
        },
    })
}

fn appearance_frame(frame: &samus_appearance::Frame) -> AdvanceInput<'_> {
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
    samus_appearance::Frame,
) {
    use samus_appearance as animation;
    let figure = animation::Figure {
        pose: super::fixtures::samus().pose,
        sprite: types::Sprite::Plain,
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
    }));
    let rules = ProductionRules::Systems(Box::new(Rules {
        appearance: Some(animation::Rules::VANILLA),
        ..Rules::default()
    }));
    let state = animation::AppearanceState {
        animation: animation::Animation {
            playhead: animation::Playhead {
                step: animation::Step::FIRST,
                time_left: animation::Frames(3),
            },
            stage: types::BoostStage::Stage0,
            laps_left: animation::LapsLeft::WithoutBooster,
        },
        kept_action: types::Action::Spinning,
        ..animation::AppearanceState::initialized(types::WholeEnergy::new(99).unwrap())
    };
    let production = Production::admit(
        ProductionSeed::Systems(
            Box::new(World {
                appearance: Some(state),
                ..World::default()
            }),
            Selection::from_fn(|system| system == System::Appearance),
        ),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let inputs = animation::Inputs {
        figure,
        figure_after: figure,
        moves: types::Set::default(),
        dash: animation::Dash::Off,
        run_held: false,
        heading_down: true,
        vertical_speed: Wrapping(0),
        energy: types::WholeEnergy::new(99).unwrap(),
        items: types::Set::default(),
        liquid: animation::Liquid::NONE,
        sounds_waiting: animation::SoundsWaiting::new(0).unwrap(),
        activities: types::Set::default(),
        shoot_held: false,
        charge: animation::Charge::new(0).unwrap(),
    };
    let mut parts = types::Set::default();
    parts[animation::FramePart::Movement] = true;
    let frame = animation::Frame {
        inputs,
        parts,
        item_controls: animation::ItemControls::Skipped,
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
        samus_appearance::Frames(2)
    );
    let mut absent = frame.clone();
    absent.inputs.figure_after.sprite = types::Sprite::ScrewAttack;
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
    assert_eq!(held.animation.playhead.step, samus_appearance::Step::SECOND);
    assert_eq!(
        held.animation.playhead.time_left,
        samus_appearance::Frames(6)
    );
    assert_eq!(held.kept_action, types::Action::Spinning);
}
