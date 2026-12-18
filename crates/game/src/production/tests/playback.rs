use core::num::NonZeroU16;

use data::assets::playback::{PadHold, ScenePad};
use types::playback::{PadAction, PadSample, ScenePhase, TimelinePlace, TimelineProgress};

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
    invalid_pad.pressed[PadAction::Fire] = true;
    assert!(matches!(
        admit(ScenePhase::Approach(TimelinePlace {
            last: invalid_pad,
            ..place
        })),
        Err(AdmissionFault::Playback)
    ));
}
