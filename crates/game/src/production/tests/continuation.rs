use super::super::{
    AdmissionFault, AppearanceContent, Content, FigureClip, FrameInput, Production,
    ProductionFault, Rules, State, System, Unsupported,
};
use flow::modes::OpeningMusicState;

use core::num::Wrapping;
use types::Pair;

#[test]
fn selected_camera_requires_state_at_admission() {
    let rules = Rules::default();
    assert_eq!(
        Production::admit_world(
            State::default(),
            types::set_of([System::Camera]),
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
        types::set_of([System::Camera]),
        Content {
            movement: Some(Box::new(super::movement_content(Wrapping(5)))),
            ..Content::default()
        },
        rules.clone(),
    )
    .unwrap();
    let different = Content {
        movement: Some(Box::new(super::movement_content(Wrapping(6)))),
        ..Content::default()
    };

    assert_eq!(
        Production::restore(&production.save().unwrap(), different, rules,),
        Err(AdmissionFault::ContentChanged)
    );
}

fn camera_room() -> camera::Room {
    camera::Room::new(
        4,
        Pair { x: 2, y: 2 },
        camera::Heights {
            while_not_rising: Wrapping(112),
            while_rising: Wrapping(128),
        },
    )
    .unwrap()
}

fn stopped_camera(camera: camera::Camera, room: &camera::Room) -> camera::Frame<'_> {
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
        screens: &[
            types::ScreenKind::Open,
            types::ScreenKind::Open,
            types::ScreenKind::Open,
            types::ScreenKind::Open,
        ],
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
        types::set_of([System::Camera]),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let room = camera_room();
    let frame = stopped_camera(camera, &room);
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(FrameInput::default()),
        Err(missing_input(System::Camera)),
    );
    assert_eq!(production.save().unwrap(), saved);
    let _ = production.advance(camera_frame(frame)).unwrap();
    let first = *production.camera().unwrap();
    assert_eq!(first.position(), camera.position());
    assert_eq!(first.vertical_fraction(), camera::VerticalFraction(0x8000));
    assert_eq!(first.seen(), frame.samus.position);
    let mut restored = Production::restore(&production.save().unwrap(), content, rules).unwrap();
    let lowered = quarter_lower(frame);
    let expected = production.advance(camera_frame(lowered)).unwrap();
    assert_eq!(restored.advance(camera_frame(lowered)), Ok(expected));
    assert_eq!(restored, production);
    let held = *restored.camera().unwrap();
    assert_eq!(held.vertical_fraction(), camera::VerticalFraction(0x4000));
}

fn quarter_lower(frame: camera::Frame<'_>) -> camera::Frame<'_> {
    let samus = frame.samus;
    let position = samus.position;
    camera::Frame {
        samus: camera::Samus {
            position: Pair {
                y: Wrapping((128 * 65536) + 0xC000),
                ..position
            },
            ..samus
        },
        ..frame
    }
}

fn camera_frame(frame: camera::Frame<'_>) -> FrameInput<'_> {
    FrameInput {
        camera: Some(frame),
        ..FrameInput::default()
    }
}

fn quiet_appearance(
    frame: &player::appearance::AppearanceFrame,
) -> crate::production::ObservedAppearance<'_> {
    crate::production::ObservedAppearance {
        frame,
        waiting: sound::SoundsWaiting::new(0).unwrap(),
    }
}

fn appearance_frame(frame: &player::appearance::AppearanceFrame) -> FrameInput<'_> {
    FrameInput {
        appearance: Some(quiet_appearance(frame)),
        ..FrameInput::default()
    }
}

struct AnimationFixture {
    production: Production,
    content: Content,
    rules: Rules,
    frame: player::appearance::AppearanceFrame,
}

fn animation() -> AnimationFixture {
    let figure = player::appearance::Figure {
        pose: super::fixtures::samus().pose,
        sprite: player::pose::Sprite::Plain,
    };
    let content = spinning_content(figure);
    let rules = Rules::default();
    let state = spinning_appearance();
    let production = Production::admit(
        Box::new(State {
            appearance: Some(state),
            ..State::default()
        }),
        types::set_of([System::Appearance]),
        content.clone(),
        rules.clone(),
    )
    .unwrap();
    let inputs = still_inputs(figure);
    AnimationFixture {
        production,
        content,
        rules,
        frame: player::appearance::AppearanceFrame {
            inputs,
            parts: types::set_of([player::appearance::FramePart::Movement]),
            item_controls: types::item_controls::ItemControlOutcome::Skipped,
            palette: player::appearance::PaletteOpportunity::Absent,
        },
    }
}

fn spinning_content(figure: player::appearance::Figure) -> Content {
    Content {
        appearance: Some(Box::new(
            AppearanceContent::new(
                Vec::from([FigureClip {
                    figure,
                    clip: player::appearance::Clip::new(
                        types::program::Program(Vec::from([
                            player::appearance::AppearanceProgram::show(
                                player::appearance::Hold::new(4).unwrap(),
                                None,
                            ),
                            player::appearance::AppearanceProgram::show(
                                player::appearance::Hold::new(6).unwrap(),
                                None,
                            ),
                            types::program::Step::Family(player::appearance::Control::Again(
                                player::appearance::Step::FIRST,
                            )),
                        ])),
                        player::appearance::ClipMarks::default(),
                    ),
                }]),
                player::appearance::Paces {
                    plain: player::appearance::Pace(Vec::new()),
                    boosted: enum_map::EnumMap::from_array(std::array::repeat(
                        player::appearance::Pace(Vec::new()),
                    )),
                },
                crate::production::pulse_colours(
                    &data::assets::samus::palettes::SamusPalettes::default(),
                ),
            )
            .unwrap(),
        )),
        ..Content::default()
    }
}

fn spinning_appearance() -> player::appearance::Appearance {
    player::appearance::Appearance {
        animation: player::appearance::Animation {
            progress: player::appearance::ClipProgress::new(
                player::appearance::Step::FIRST,
                player::appearance::Frames(3),
            ),
            stage: player::appearance::BoostStage::Stage0,
            laps_left: player::appearance::LapsLeft::WithoutBooster,
        },
        kept_action: player::pose::Action::Spinning,
        ..player::appearance::Appearance::initialized(types::WholeEnergy::new(99).unwrap())
    }
}

fn still_inputs(figure: player::appearance::Figure) -> player::appearance::Inputs {
    player::appearance::Inputs {
        figure,
        figure_after: figure,
        moves: types::Set::default(),
        dash: player::appearance::Dash::Off,
        run_held: player::appearance::ButtonHold::Released,
        heading_down: player::appearance::DrawVerticalHeading::Down,
        vertical_speed: Wrapping(0),
        energy: types::WholeEnergy::new(99).unwrap(),
        items: types::Set::default().into(),
        liquid: player::appearance::Liquid::NONE,
        activities: types::Set::default(),
        shoot_held: player::appearance::ButtonHold::Released,
        charge: player::appearance::Charge::new(0).unwrap(),
    }
}

fn screw_attack_frame(
    frame: &player::appearance::AppearanceFrame,
) -> player::appearance::AppearanceFrame {
    let base = frame.clone();
    let inputs = base.inputs;
    let figure = inputs.figure_after;
    player::appearance::AppearanceFrame {
        inputs: player::appearance::Inputs {
            figure_after: player::appearance::Figure {
                sprite: player::pose::Sprite::ScrewAttack,
                ..figure
            },
            ..inputs
        },
        ..base
    }
}

fn refuse_missing_clip(production: &mut Production, frame: &player::appearance::AppearanceFrame) {
    let absent = screw_attack_frame(frame);
    assert_eq!(
        production.advance(appearance_frame(&absent)),
        Err(ProductionFault::Appearance(
            player::appearance::AppearanceRefusal::Clip(player::appearance::MissingClip(
                absent.inputs.figure_after
            ))
        ))
    );
}

#[test]
fn animation_carries_hold_through_restore_and_missing_clip_refuses_without_advancing() {
    let AnimationFixture {
        mut production,
        content,
        rules,
        frame,
    } = animation();
    let bus = production
        .advance(appearance_frame(&frame))
        .expect("appearance outputs");
    assert_eq!(
        bus.appearance.unwrap().sounds,
        player::PlayerSoundOffers::NONE
    );
    let saved = production.save().unwrap();
    let held = production.appearance().unwrap();
    assert_eq!(
        held.animation.progress.time_left(),
        player::appearance::Frames(2)
    );
    refuse_missing_clip(&mut production, &frame);
    assert_eq!(production.save().unwrap(), saved);
    let mut restored = Production::restore(&saved, content, rules).unwrap();
    for _ in 0..2 {
        let expected = production.advance(appearance_frame(&frame)).unwrap();
        assert_eq!(restored.advance(appearance_frame(&frame)), Ok(expected));
    }
    assert_eq!(restored, production);
    let appearance = restored.appearance().unwrap();
    assert_eq!(
        appearance.animation.progress.step(),
        player::appearance::Step::SECOND
    );
    assert_eq!(
        appearance.animation.progress.time_left(),
        player::appearance::Frames(6)
    );
    assert_eq!(appearance.kept_action, player::pose::Action::Spinning);
}

#[test]
fn selected_systems_commit_together_after_the_later_input_arrives() {
    let fixture = animation();
    let frame = fixture.frame;
    let camera = camera_seed();
    let mut production = admit_three_systems(&fixture.production, camera, fixture.content);
    let saved = production.save().unwrap();
    assert_eq!(
        production.advance(appearance_frame(&frame)),
        Err(missing_input(System::Camera)),
    );
    assert_eq!(production.save().unwrap(), saved);

    let room = camera_room();
    let camera_frame = stopped_camera(camera, &room);
    let borrowed = FrameInput {
        appearance: Some(quiet_appearance(&frame)),
        camera: Some(camera_frame),
        ..FrameInput::default()
    };
    assert_eq!(
        production.advance(borrowed),
        Err(missing_input(System::Progress)),
    );
    assert_eq!(production.save().unwrap(), saved);

    let reports = [session::progress::Report::ZebetiteDestroyed];
    let bus = production
        .advance(FrameInput {
            progress: Some(&reports),
            ..borrowed
        })
        .unwrap();
    assert_eq!(bus.appearance, Some(quiet_outputs()));
    assert_eq!(bus.progress, Some(session::progress::Asked::Nothing));
    assert_committed_together(production.composed().unwrap());
}

fn admit_three_systems(
    appearance: &Production,
    camera: camera::Camera,
    content: Content,
) -> Production {
    Production::admit_world(
        State {
            camera: Some(camera),
            progress: Some(session::progress::Progress::default()),
            appearance: appearance.appearance().copied(),
            ..State::default()
        },
        types::set_of([System::Appearance, System::Camera, System::Progress]),
        content,
        Rules::default(),
    )
    .unwrap()
}

const fn missing_input(system: System) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::MissingSystemInput(system))
}

const fn quiet_outputs() -> player::appearance::FrameOutputs {
    player::appearance::FrameOutputs {
        contact: None,
        dry_colours: None,
        samus_colours: None,
        hurt_colours: None,
        sounds: player::appearance::PlayerSoundOffers::NONE,
        passage_entry: None,
    }
}

fn assert_committed_together(world: &State<OpeningMusicState>) {
    assert_eq!(world.progress.as_ref().unwrap().zebetites.get(), 1);
    assert_eq!(
        world.camera.unwrap().vertical_fraction(),
        camera::VerticalFraction(0x8000)
    );
    assert_eq!(
        world.appearance.unwrap().animation.progress.time_left(),
        player::appearance::Frames(2)
    );
}

#[test]
fn camera_checkpoint_carries_only_its_selected_state() {
    let seed = State {
        camera: Some(camera_seed()),
        ..State::default()
    };
    let old = crate::exact::checkpoint::save_world(&seed).unwrap();
    let run = Production::admit_world(
        seed,
        types::set_of([System::Camera]),
        Content::default(),
        Rules::default(),
    )
    .unwrap();
    let saved = run.save().unwrap();
    assert_eq!(run.composed(), None);
    assert_eq!(
        saved.state,
        canonical::try_to_bytes(run.camera().unwrap()).unwrap()
    );
    assert_eq!(run.restore_from(&saved).unwrap(), run);
    let retired = super::super::SavedProduction {
        state: old,
        ..saved
    };
    let local = run.restore_from(&retired);
    let fresh = Production::restore(&retired, Content::default(), Rules::default());
    assert_eq!(local, fresh);
    assert_eq!(local.ok(), None);
}

#[test]
fn camera_and_progress_commit_together_only_when_both_inputs_arrive() {
    let seed = State {
        camera: Some(camera_seed()),
        progress: Some(session::progress::Progress::default()),
        ..State::default()
    };
    let admit = |selection| {
        Production::admit_world(
            seed.clone(),
            selection,
            Content::default(),
            Rules::default(),
        )
    };
    assert_eq!(
        admit(types::set_of([System::Camera])),
        Err(AdmissionFault::WrongScope)
    );
    let mut run = admit(types::set_of([System::Camera, System::Progress])).unwrap();
    let before = run.save().unwrap();
    let room = camera_room();
    let input = camera_frame(stopped_camera(camera_seed(), &room));
    assert_eq!(run.advance(input), Err(missing_input(System::Progress)));
    assert_eq!(run.save().unwrap(), before);
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let retry = FrameInput {
        progress: Some(&reports),
        ..input
    };
    let mut fresh = Production::restore(&before, Content::default(), Rules::default()).unwrap();
    let output = run.advance(retry).unwrap();
    assert_eq!(fresh.advance(retry), Ok(output));
    assert_eq!(run, fresh);
    assert_ne!(run.camera(), seed.camera.as_ref());
    assert_ne!(run.progress(), seed.progress.as_ref());
}

#[test]
fn appearance_checkpoint_replaces_the_world_and_rejects_unrelated_state() {
    let AnimationFixture {
        production,
        content,
        rules,
        ..
    } = animation();
    let saved = production.save().unwrap();
    let state = production.appearance().copied().unwrap();
    assert_eq!(production.composed(), None);
    assert_eq!(saved.state, canonical::try_to_bytes(&state).unwrap());
    assert_eq!(production.restore_from(&saved).unwrap(), production);
    let old = State {
        appearance: Some(state),
        ..State::default()
    };
    let retired = super::super::SavedProduction {
        state: crate::exact::checkpoint::save_world(&old).unwrap(),
        ..saved
    };
    let local = production.restore_from(&retired);
    let fresh = Production::restore(&retired, content.clone(), rules.clone());
    assert_eq!(local, fresh);
    assert_eq!(local.ok(), None);
    let mixed = State {
        camera: Some(camera_seed()),
        ..old
    };
    assert_eq!(
        Production::admit_world(mixed, types::set_of([System::Appearance]), content, rules),
        Err(AdmissionFault::WrongScope)
    );
}
