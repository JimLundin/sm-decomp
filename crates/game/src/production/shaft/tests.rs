use super::*;
use rooms::doors::FadeTime;

fn passing(phase: Phase) -> Doors {
    Doors::Passing(Passage {
        phase,
        door: rooms::doors::Door {
            doorway: types::DoorwayId(0),
            items_dark: rooms::doors::ItemVisibility::Visible,
        },
        arrival: None,
        slide_frames: 0,
        contents: rooms::doors::ContentsProgress::BeforeSet,
        pending_music: Vec::new(),
    })
}

#[test]
fn the_passage_fade_is_the_doors_phase_and_none_outside_a_fade() {
    assert_eq!(
        passage_fade(&passing(Phase::Darkening(FadeTime(3)))),
        Ok(PassageFade::darkening(3))
    );
    assert_eq!(
        passage_fade(&passing(Phase::Brightening(FadeTime(3)))),
        Ok(PassageFade::brightening(3))
    );
    assert_eq!(
        passage_fade(&passing(Phase::Quieting {
            asked: rooms::doors::SilenceRequest::Unsent
        })),
        Ok(None)
    );
    assert_eq!(passage_fade(&Doors::Play), Ok(None));
    assert_eq!(
        passage_fade(&passing(Phase::Darkening(FadeTime(14)))),
        Err(LightsFault::FadeSteps)
    );
}
