use core::num::NonZeroU16;

use data::assets::playback::{PadHold, ScenePad};
use scenes::playback::{PadAction, PadSample, ScenePhase, TimelinePlace, TimelineProgress};

use crate::production::{AdmissionFault, Production, Rules, SceneContent};
use crate::{IntroState, ModeState};

#[test]
fn playback_admission_checks_the_saved_phase_against_its_content() {
    let sample = PadSample::walking_left();
    let hold = PadHold {
        turns: NonZeroU16::MIN,
        sample,
    };
    let content = SceneContent::Playback(
        ScenePad {
            battle: vec![hold],
            approach: vec![hold; 2],
            watch: vec![hold; 3],
        }
        .into(),
    );
    let admit = |phase| {
        Production::admit_scene(
            ModeState::Intro(IntroState::Playback(phase)),
            content.clone(),
            Rules::default(),
        )
    };
    let place = TimelinePlace {
        progress: TimelineProgress(2),
        last: sample,
    };
    assert!(admit(ScenePhase::Approach(place)).is_ok());
    assert!(admit(ScenePhase::Watch(place)).is_ok());
    assert!(matches!(
        admit(ScenePhase::Battle(place)),
        Err(AdmissionFault::Playback)
    ));

    let mut invalid_pad = sample;
    invalid_pad.pressed.insert(PadAction::Fire);
    assert!(matches!(
        admit(ScenePhase::Approach(TimelinePlace {
            last: invalid_pad,
            ..place
        })),
        Err(AdmissionFault::Playback)
    ));
}

#[test]
fn selected_scene_advances_and_preserves_unselected_play_across_restore() {
    use crate::State;
    use crate::production::tests::{fixtures, movement_content};
    use crate::production::{Content, SceneFrame, SceneOutputs, Selection, System, playback};
    use core::num::Wrapping;

    let sample = PadSample::walking_left();
    let hold = PadHold {
        turns: NonZeroU16::MIN,
        sample,
    };
    let scene = SceneContent::Playback(
        ScenePad {
            battle: vec![hold; 3],
            approach: vec![hold; 3],
            watch: vec![hold; 3],
        }
        .into(),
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
        Selection::from_fn(|system| system == System::Scene),
        content.clone(),
        rules.clone(),
    )
    .unwrap();

    let start = SceneFrame::Playback(playback::Cut {
        start: Some(playback::SceneStart::Battle),
        actor: None,
    });
    let bus = production.advance(start.into()).unwrap();
    let Some(SceneOutputs::Playback(report)) = bus.scene else {
        panic!("expected a selected playback result");
    };
    assert_eq!(report.start, Some(playback::Handoff::StartBattle));
    assert!(bus.movement.is_none());
    assert_eq!(production.world().movement, Some(movement));

    let saved = production.save().unwrap();
    let mut restored = Production::restore(&saved, content, rules).unwrap();
    let step = SceneFrame::Playback(playback::Cut {
        start: None,
        actor: Some((playback::WholeX(0), playback::CrossfadeCount(0))),
    });
    let direct = production.advance(step.into()).unwrap();
    assert_eq!(restored.advance(step.into()), Ok(direct.clone()));
    let Some(SceneOutputs::Playback(playback)) = direct.scene else {
        panic!("expected a selected playback result");
    };
    assert!(playback.actor.is_some());
    assert!(direct.movement.is_none());
    assert_eq!(production.world().movement, Some(movement));
    assert_eq!(restored.world().movement, Some(movement));
    assert_eq!(restored.save().unwrap(), production.save().unwrap());
}
