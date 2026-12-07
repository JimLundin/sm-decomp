use super::*;
use data::assets::world::doorways::ESCAPE_58_TO_RIDLEY;
use rooms::doors::FadeTime;

const START: Passage = Passage::through(rooms::doors::Door {
    doorway: types::DoorwayId(RIDLEY_TO_ESCAPE_58.0),
    items_dark: false,
});

#[test]
fn return_work_precedes_publication_once() {
    let mut timing = ReturnTiming::default();
    let darkening = Doors::Passing(Passage {
        phase: Phase::Darkening(FadeTime::START),
        ..START
    });
    let site = Some(0x0090_c5df);
    assert!(!timing.ready(
        Some(RIDLEY_TO_ESCAPE_58),
        Doors::Passing(START),
        false,
        site
    ));
    assert!(!timing.ready(Some(ESCAPE_58_TO_RIDLEY), darkening, false, site));
    assert!(!timing.ready(
        Some(RIDLEY_TO_ESCAPE_58),
        darkening,
        false,
        Some(0x0082_da3d)
    ));
    assert!(timing.ready(Some(RIDLEY_TO_ESCAPE_58), darkening, false, site));
    let checkpoint = timing;
    assert!(!timing.ready(Some(RIDLEY_TO_ESCAPE_58), darkening, false, site));
    assert!(!timing.ready(Some(RIDLEY_TO_ESCAPE_58), darkening, true, None));
    assert!(timing.ready(Some(RIDLEY_TO_ESCAPE_58), darkening, true, None));
    let mut restored = checkpoint;
    assert!(!restored.ready(Some(RIDLEY_TO_ESCAPE_58), darkening, true, None));
    assert!(restored.ready(Some(RIDLEY_TO_ESCAPE_58), darkening, true, None));
}
