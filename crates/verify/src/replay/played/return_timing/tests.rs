use super::*;
use data::assets::world::doorways::ESCAPE_58_TO_RIDLEY;
use rooms::doors::FadeTime;

const START: Passage = Passage::through(rooms::doors::Door {
    doorway: types::DoorwayId(RIDLEY_TO_ESCAPE_58.0),
    items_dark: rooms::doors::ItemVisibility::Visible,
});

#[test]
fn native_contents_readiness_takes_precedence_over_generic_work_readiness() {
    let published = CutTiming {
        ready: true,
        publishes: true,
    };
    let pending = ContentsWork {
        progress: ContentsProgress::RoomSet,
        ready: false,
    };
    assert_eq!(published.contents_work(true, Some(pending)), pending);

    let interrupted = CutTiming {
        ready: false,
        publishes: false,
    };
    assert_eq!(
        interrupted.contents_work(true, None),
        ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: true
        }
    );
    assert_eq!(
        interrupted.contents_work(false, None),
        ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: false
        }
    );
}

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
        &Doors::Passing(START),
        false,
        site
    ));
    assert!(!timing.ready(Some(ESCAPE_58_TO_RIDLEY), &darkening, false, site));
    assert!(!timing.ready(
        Some(RIDLEY_TO_ESCAPE_58),
        &darkening,
        false,
        Some(0x0082_da3d)
    ));
    assert!(timing.ready(Some(RIDLEY_TO_ESCAPE_58), &darkening, false, site));
    let checkpoint = timing;
    assert!(!timing.ready(Some(RIDLEY_TO_ESCAPE_58), &darkening, false, site));
    assert!(!timing.ready(Some(RIDLEY_TO_ESCAPE_58), &darkening, true, None));
    assert!(timing.ready(Some(RIDLEY_TO_ESCAPE_58), &darkening, true, None));
    let mut restored = checkpoint;
    assert!(!restored.ready(Some(RIDLEY_TO_ESCAPE_58), &darkening, true, None));
    assert!(restored.ready(Some(RIDLEY_TO_ESCAPE_58), &darkening, true, None));
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_room_set_checkpoint_keeps_population_placement_pending() {
    use rooms::doors::ContentsOpportunity::{Population, RoomSet};

    let sources = super::super::tests::sources();
    let lock = super::super::read_lock(&sources).unwrap();
    let mut rows = super::super::open_rows(&sources, &lock, CONTENTS_ROW).unwrap();
    let seed = rows.record(0).unwrap();
    let controller = super::super::seed_controller(&seed).unwrap();
    let movement = super::super::movement::Content::load(&sources.rom).unwrap();
    let content = super::super::connected::Content {
        appearance: super::super::appearance::Content::from_rom(&movement.rom).unwrap(),
        movement,
    };
    let witnesses = rows.witnesses().unwrap();
    let mut live = super::super::Run::from_record(&seed, &content, &witnesses).unwrap();
    rows.replay(seed, controller, 1..=279, None, |mut restored, turn, _| {
        let live_output = turn.advance(&mut live)?;
        if let Some(replayed) = restored.as_mut() {
            turn.check_continuation(replayed, &live, &live_output)?;
        }
        if (178..=186).contains(&turn.cut) {
            let expected = match turn.cut {
                179 => &[RoomSet][..],
                184 => &[Population][..],
                _ => &[],
            };
            assert_eq!(live_output.1.doors.contents, expected, "cut {}", turn.cut);
        }
        match turn.cut {
            179 => {
                let checkpoint = live.state.passage_checkpoint();
                let mut replayed = live.clone();
                replayed.state.passage.doors = Doors::Play;
                replayed.state.restore_passage(&checkpoint).unwrap();
                assert!(matches!(
                    replayed.state.passage.doors,
                    Doors::Passing(Passage {
                        contents: ContentsProgress::RoomSet,
                        ..
                    })
                ));
                restored = Some(replayed);
            }
            186 => {
                assert!(matches!(
                    live.state.passage.doors,
                    Doors::Passing(Passage {
                        phase: Phase::Arriving {
                            n: rooms::doors::WorkFrames::HIGHEST,
                            ..
                        },
                        contents: ContentsProgress::Population,
                        ..
                    })
                ));
            }
            _ => {}
        }
        Ok(restored)
    })
    .unwrap();
}
