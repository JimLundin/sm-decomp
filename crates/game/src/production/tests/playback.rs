use core::num::NonZeroU16;

use data::assets::playback::{PadHold, ScenePad};
use scenes::playback::{
    PadAction, PadSample, ScenePhase, TimelineFault, TimelinePlace, TimelineProgress,
};

use crate::production::{AdmissionFault, Production, Rules, SceneContent};
use crate::{IntroState, ModeState};

fn paced_content(hold: PadHold) -> SceneContent {
    SceneContent::Playback(
        ScenePad {
            battle: Vec::from([hold]),
            approach: Vec::from_iter(std::iter::repeat_n(hold, 2)),
            watch: Vec::from_iter(std::iter::repeat_n(hold, 3)),
        }
        .try_into()
        .unwrap(),
    )
}

fn admitted_phase(
    phase: ScenePhase,
    content: &SceneContent,
) -> Result<Option<ScenePhase>, AdmissionFault> {
    Production::admit_scene(
        ModeState::Intro(IntroState::Playback(phase)),
        content.clone(),
        Rules::default(),
    )
    .map(|run| run.playback_phase())
}

#[test]
fn playback_admission_checks_the_saved_phase_against_its_content() {
    let sample = PadSample::walking_left();
    let hold = PadHold {
        turns: NonZeroU16::MIN,
        sample,
    };
    let content = paced_content(hold);
    let admit = |phase| admitted_phase(phase, &content);
    let place = TimelinePlace {
        progress: TimelineProgress(2),
        last: sample,
    };
    assert_eq!(
        admit(ScenePhase::Approach(place)),
        Ok(Some(ScenePhase::Approach(place)))
    );
    assert_eq!(
        admit(ScenePhase::Watch(place)),
        Ok(Some(ScenePhase::Watch(place)))
    );
    assert_eq!(
        admit(ScenePhase::Battle(place)),
        Err(AdmissionFault::Playback)
    );

    let mut invalid_pad = sample;
    invalid_pad.pressed.insert(PadAction::Fire);
    assert_eq!(
        admit(ScenePhase::Approach(TimelinePlace {
            last: invalid_pad,
            ..place
        })),
        Err(AdmissionFault::Playback)
    );
}

#[test]
fn playback_refuses_invalid_timelines_after_asset_decode() {
    let walk = PadSample::walking_left();
    let hold = PadHold {
        turns: NonZeroU16::MIN,
        sample: walk,
    };
    let valid = ScenePad {
        battle: Vec::from([hold]),
        approach: Vec::from([hold]),
        watch: Vec::from([hold]),
    };
    for RefusedPad { pad, fault } in pressed_without_hold(&valid, hold)
        .into_iter()
        .chain(misshapen(&valid, hold))
    {
        assert_eq!(
            crate::production::playback::Content::try_from(decoded(&pad)),
            Err(fault)
        );
    }
    let accepted = crate::production::playback::Content::try_from(decoded(&valid)).unwrap();
    assert_eq!(
        canonical::try_identity_bytes(&accepted).unwrap(),
        canonical::try_identity_bytes(&valid).unwrap()
    );
}

struct RefusedPad {
    pad: ScenePad,
    fault: TimelineFault,
}

fn decoded(pad: &ScenePad) -> ScenePad {
    let bytes = canonical::try_to_bytes(pad).unwrap();
    canonical::from_bytes::<ScenePad>(&bytes).unwrap()
}

fn pressed_without_hold(valid: &ScenePad, hold: PadHold) -> [RefusedPad; 3] {
    let mut pressed = hold;
    pressed.sample.pressed.insert(PadAction::Fire);
    [
        RefusedPad {
            pad: ScenePad {
                battle: Vec::from([pressed]),
                ..valid.clone()
            },
            fault: TimelineFault::PressWithoutHold,
        },
        RefusedPad {
            pad: ScenePad {
                approach: Vec::from([hold, pressed, hold]),
                ..valid.clone()
            },
            fault: TimelineFault::PressWithoutHold,
        },
        RefusedPad {
            pad: ScenePad {
                watch: Vec::from([pressed]),
                ..valid.clone()
            },
            fault: TimelineFault::PressWithoutHold,
        },
    ]
}

fn misshapen(valid: &ScenePad, hold: PadHold) -> [RefusedPad; 3] {
    [
        RefusedPad {
            pad: ScenePad {
                battle: Vec::new(),
                ..valid.clone()
            },
            fault: TimelineFault::Empty,
        },
        RefusedPad {
            pad: ScenePad {
                watch: Vec::from([PadHold {
                    sample: PadSample::neutral(),
                    ..hold
                }]),
                ..valid.clone()
            },
            fault: TimelineFault::UnfinishedWalk,
        },
        RefusedPad {
            pad: ScenePad {
                battle: Vec::from_iter(std::iter::repeat_n(
                    PadHold {
                        turns: NonZeroU16::MAX,
                        ..hold
                    },
                    usize::from(u16::MAX) + 3,
                )),
                ..valid.clone()
            },
            fault: TimelineFault::TooLong,
        },
    ]
}

#[test]
fn selected_scene_advances_and_preserves_unselected_play_across_restore() {
    use crate::production::tests::fixtures;
    use crate::production::{SceneFrame, playback};

    let mut sample = PadSample::walking_left();
    sample.pressed.insert(PadAction::Left);
    let hold = PadHold {
        turns: NonZeroU16::MIN,
        sample,
    };
    let rules = Rules::default();
    let content = left_walk_content(hold);
    let movement = fixtures::samus();
    let mut production = admit_playback(movement, content.clone(), rules.clone());

    let start = SceneFrame::Playback(scene_cut(Some(playback::SceneStart::Battle)));
    let bus = production.advance(start.into()).unwrap();
    let report = selected_playback(bus.scene);
    assert_eq!(report.start, Some(playback::Handoff::StartBattle));
    let pad = report.actor.unwrap().pad.unwrap();
    assert_eq!(pad.current, sample);
    assert_eq!(pad.previous, PadSample::neutral());
    assert_eq!(bus.movement, None, "bus.movement must be None");
    assert_eq!(production.movement().copied(), Some(movement));

    let saved = production.save().unwrap();
    let mut restored = Production::restore(&saved, content, rules).unwrap();
    let step = SceneFrame::Playback(scene_cut(None));
    let direct = production.advance(step.into()).unwrap();
    assert_eq!(restored.advance(step.into()), Ok(direct.clone()));
    let playback = selected_playback(direct.scene);
    let held_pad = playback.actor.unwrap().pad.unwrap();
    assert_eq!(held_pad.current, sample.held_on());
    assert_eq!(held_pad.previous, sample);
    assert_eq!(direct.movement, None, "direct.movement must be None");
    assert_eq!(production.movement().copied(), Some(movement));
    assert_eq!(restored.movement().copied(), Some(movement));
    assert_eq!(restored.save().unwrap(), production.save().unwrap());
}

fn selected_playback(
    scene: Option<crate::production::SceneOutputs>,
) -> crate::production::playback::CutReport {
    scene
        .and_then(crate::production::SceneOutputs::playback)
        .expect("expected a selected playback result")
}

fn left_walk_content(hold: PadHold) -> crate::production::Content {
    let scene = SceneContent::Playback(
        ScenePad {
            battle: Vec::from([PadHold {
                turns: NonZeroU16::new(3).unwrap(),
                ..hold
            }]),
            approach: Vec::from_iter(std::iter::repeat_n(hold, 3)),
            watch: Vec::from_iter(std::iter::repeat_n(hold, 3)),
        }
        .try_into()
        .unwrap(),
    );
    crate::production::Content {
        scene: Some(scene),
        movement: Some(Box::new(crate::production::tests::movement_content(
            core::num::Wrapping(5),
        ))),
        ..crate::production::Content::default()
    }
}

fn admit_playback(
    movement: player::movement::Samus,
    content: crate::production::Content,
    rules: Rules,
) -> Production {
    Production::admit_world(
        crate::State {
            mode: Some(ModeState::Intro(IntroState::Playback(ScenePhase::Off))),
            movement: Some(movement),
            ..crate::State::default()
        },
        types::set_of([crate::production::System::Scene]),
        content,
        rules,
    )
    .unwrap()
}

const fn scene_cut(
    start: Option<crate::production::playback::SceneStart>,
) -> crate::production::playback::Cut {
    use crate::production::playback;
    playback::Cut {
        start,
        actor: Some(playback::TurnReadings {
            samus_x: playback::WholeX(0),
            crossfade: playback::CrossfadeCount(0),
        }),
    }
}

fn paired_playback() -> Production {
    use crate::production::{Content, System};
    let seed = crate::State {
        mode: Some(ModeState::Intro(IntroState::Playback(ScenePhase::Off))),
        progress: Some(session::progress::Progress::default()),
        ..crate::State::default()
    };
    let bytes = crate::exact::checkpoint::save_world(&seed).unwrap();
    let content = Content {
        scene: Some(paced_content(PadHold {
            sample: PadSample::walking_left(),
            turns: NonZeroU16::MIN,
        })),
        ..Content::default()
    };
    let live = Production::admit_world(
        seed,
        types::set_of([System::Scene, System::Progress]),
        content,
        Rules::default(),
    )
    .unwrap();
    assert_eq!(live.independent(), None);
    assert_eq!(live.save().unwrap().state, bytes);
    live
}

#[test]
fn intro_and_progress_retry_a_refused_frame_in_order() {
    use crate::production::{
        FrameInput, ProductionFault, SceneFrame, System, Unsupported, playback,
    };
    let mut live = paired_playback();
    let before = live.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let scene = SceneFrame::Playback(scene_cut(Some(playback::SceneStart::Battle)));
    for (failure, incomplete) in [
        (System::Progress, FrameInput::default()),
        (System::Scene, reports.as_slice().into()),
    ] {
        assert_eq!(
            live.advance(incomplete),
            Err(ProductionFault::Unsupported(
                Unsupported::MissingSystemInput(failure)
            ))
        );
        assert_eq!(live.save().unwrap(), before);
    }
    let mut local = live.restore_from(&before).unwrap();
    let mut fresh =
        Production::restore(&before, live.checkpoint_content(), Rules::default()).unwrap();
    let input = FrameInput {
        scene: Some(scene),
        progress: Some(&reports),
        ..FrameInput::default()
    };
    let turn = live.advance(input).unwrap();
    assert_eq!(turn.progress, Some(session::progress::Asked::Nothing));
    assert_ne!(live.playback_phase(), Some(ScenePhase::Off));
    assert_eq!(live.progress().unwrap().zebetites.get(), 1);
    for resumed in [&mut local, &mut fresh] {
        assert_eq!(resumed.advance(input), Ok(turn.clone()));
        assert_eq!(resumed.save().unwrap(), live.save().unwrap());
    }
}

#[test]
fn playback_refuses_another_intro_scene_under_the_same_identity() {
    use crate::production::SavedProduction;
    let live = paired_playback();
    let before = live.save().unwrap();
    let invalid = crate::State {
        mode: Some(ModeState::Intro(IntroState::Discovery(Box::new(
            scenes::discovery::state::DiscoveryState::dormant(),
        )))),
        progress: live.progress().cloned(),
        ..crate::State::default()
    };
    let forged = SavedProduction {
        state: crate::exact::checkpoint::save_world(&invalid).unwrap(),
        ..before.clone()
    };
    assert_eq!(live.restore_from(&forged), Err(AdmissionFault::WrongScope));
    assert_eq!(
        Production::restore(&forged, live.checkpoint_content(), Rules::default()),
        Err(AdmissionFault::WrongScope)
    );
    assert_eq!(live.save().unwrap(), before);
    assert_eq!(live.restore_from(&before), Ok(live));
}

fn playback_with_audio() -> Production {
    use super::fixtures;
    use crate::production::{Content, System};
    let original = paired_playback();
    let seed = original.scene_scope().unwrap().checkpoint();
    let content = original.checkpoint_content();
    Production::admit_world(
        crate::State {
            audio: Some(Box::new(fixtures::transport())),
            ..seed
        },
        types::set_of([System::Progress, System::Audio, System::Scene]),
        Content {
            audio: Some(Box::new(fixtures::audio_content())),
            ..content
        },
        Rules::default(),
    )
    .unwrap()
}

#[test]
fn intro_commits_audio_and_progress_together_after_a_complete_cut() {
    use super::fixtures;
    use crate::production::{
        AudioFrame, FrameInput, ProductionFault, SceneFrame, System, Unsupported, playback,
    };
    let mut live = playback_with_audio();
    let saved = live.save().unwrap();
    let mut resumed = live.restore_from(&saved).unwrap();
    let audio = AudioFrame {
        work: &[],
        cadence: fixtures::silent_cadence(),
    };
    let reports = [session::progress::Report::ZebetiteDestroyed];
    let separate = FrameInput::from(audio);
    let partial = FrameInput {
        progress: Some(&reports),
        ..separate
    };
    assert_eq!(
        live.advance(partial),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert_eq!(live.save().unwrap(), saved);
    let input = FrameInput {
        scene: Some(SceneFrame::Playback(scene_cut(Some(
            playback::SceneStart::Battle,
        )))),
        ..partial
    };
    let turn = live.advance(input).unwrap();
    assert_ne!(turn.audio, None);
    assert_eq!(live.progress().unwrap().zebetites.get(), 1);
    assert_eq!(resumed.advance(input), Ok(turn));
    assert_eq!(resumed.save().unwrap(), live.save().unwrap());
}

#[test]
fn moving_with_a_dormant_scene_keeps_the_scene_and_transport_across_restore() {
    use super::{empty_world, fixtures, movement, movement_frame, stimuli};
    use crate::production::System;
    let fixture = movement();
    let seed = crate::State {
        mode: Some(ModeState::Intro(IntroState::Playback(ScenePhase::Off))),
        movement: Some(fixtures::samus()),
        audio: Some(Box::new(fixtures::transport())),
        ..crate::State::default()
    };
    let mut live = Production::admit_world(
        seed.clone(),
        types::set_of([System::Movement]),
        fixture.content,
        fixture.rules,
    )
    .unwrap();
    let world = empty_world();
    let input = movement_frame(stimuli(), &world);
    let _ = live.advance(input).unwrap();
    assert_ne!(live.movement(), seed.movement.as_ref());
    assert_eq!(live.mode(), seed.mode.as_ref());
    assert_eq!(live.transport(), seed.audio.as_deref());
    let saved = live.save().unwrap();
    let expected = crate::State {
        movement: live.movement().copied(),
        ..seed
    };
    assert_eq!(
        saved.state,
        crate::exact::checkpoint::save_world(&expected).unwrap()
    );
    let mut restored = live.restore_from(&saved).unwrap();
    assert_eq!(live, restored);
    assert_eq!(restored.advance(input), Ok(live.advance(input).unwrap()));
    assert_eq!(live, restored);
}
