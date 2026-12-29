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
    .map(|run| match &run.state().mode {
        &Some(ModeState::Intro(IntroState::Playback(selected))) => Some(selected),
        _ => None,
    })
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
    let mut pressed_without_hold = hold;
    pressed_without_hold.sample.pressed.insert(PadAction::Fire);
    let decoded = |pad: &ScenePad| {
        let bytes = canonical::try_to_bytes(pad).unwrap();
        canonical::from_bytes::<ScenePad>(&bytes).unwrap()
    };
    for (pad, fault) in [
        (
            ScenePad {
                battle: Vec::from([pressed_without_hold]),
                ..valid.clone()
            },
            TimelineFault::PressWithoutHold,
        ),
        (
            ScenePad {
                approach: Vec::from([hold, pressed_without_hold, hold]),
                ..valid.clone()
            },
            TimelineFault::PressWithoutHold,
        ),
        (
            ScenePad {
                watch: Vec::from([pressed_without_hold]),
                ..valid.clone()
            },
            TimelineFault::PressWithoutHold,
        ),
        (
            ScenePad {
                battle: Vec::new(),
                ..valid.clone()
            },
            TimelineFault::Empty,
        ),
        (
            ScenePad {
                watch: Vec::from([PadHold {
                    sample: PadSample::neutral(),
                    ..hold
                }]),
                ..valid.clone()
            },
            TimelineFault::DoesNotFinishWalking,
        ),
        (
            ScenePad {
                battle: Vec::from_iter(std::iter::repeat_n(
                    PadHold {
                        turns: NonZeroU16::MAX,
                        ..hold
                    },
                    usize::from(u16::MAX) + 3,
                )),
                ..valid.clone()
            },
            TimelineFault::TooLong,
        ),
    ] {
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

#[test]
fn selected_scene_advances_and_preserves_unselected_play_across_restore() {
    use crate::State;
    use crate::production::tests::{fixtures, movement_content};
    use crate::production::{Content, SceneFrame, SceneOutputs, System, playback};
    use core::num::Wrapping;

    let mut sample = PadSample::walking_left();
    sample.pressed.insert(PadAction::Left);
    let hold = PadHold {
        turns: NonZeroU16::MIN,
        sample,
    };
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
    let rules = Rules::default();
    let content = Content {
        scene: Some(scene),
        movement: Some(Box::new(movement_content(Wrapping(5)))),
        ..Content::default()
    };
    let movement = fixtures::samus();
    let mut production = Production::admit_world(
        State {
            mode: Some(ModeState::Intro(IntroState::Playback(ScenePhase::Off))),
            movement: Some(movement),
            ..State::default()
        },
        types::set_of([System::Scene]),
        content.clone(),
        rules.clone(),
    )
    .unwrap();

    let start = SceneFrame::Playback(playback::Cut {
        start: Some(playback::SceneStart::Battle),
        actor: Some(playback::TurnReadings {
            samus_x: playback::WholeX(0),
            crossfade: playback::CrossfadeCount(0),
        }),
    });
    let bus = production.advance(start.into()).unwrap();
    let report = bus
        .scene
        .and_then(SceneOutputs::playback)
        .expect("expected a selected playback result");
    assert_eq!(report.start, Some(playback::Handoff::StartBattle));
    let pad = report.actor.unwrap().pad.unwrap();
    assert_eq!(pad.current, sample);
    assert_eq!(pad.previous, PadSample::neutral());
    assert_eq!(bus.movement, None, "bus.movement must be None");
    assert_eq!(production.world().movement, Some(movement));

    let saved = production.save().unwrap();
    let mut restored = Production::restore(&saved, content, rules).unwrap();
    let step = SceneFrame::Playback(playback::Cut {
        start: None,
        actor: Some(playback::TurnReadings {
            samus_x: playback::WholeX(0),
            crossfade: playback::CrossfadeCount(0),
        }),
    });
    let direct = production.advance(step.into()).unwrap();
    assert_eq!(restored.advance(step.into()), Ok(direct.clone()));
    let playback = direct
        .scene
        .and_then(SceneOutputs::playback)
        .expect("expected a selected playback result");
    let held_pad = playback.actor.unwrap().pad.unwrap();
    assert_eq!(held_pad.current, sample.held_on());
    assert_eq!(held_pad.previous, sample);
    assert_eq!(direct.movement, None, "direct.movement must be None");
    assert_eq!(production.world().movement, Some(movement));
    assert_eq!(restored.world().movement, Some(movement));
    assert_eq!(restored.save().unwrap(), production.save().unwrap());
}
