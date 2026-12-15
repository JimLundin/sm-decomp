use crate::replay::played::rows::Playback;

use super::*;
use PassagePublication::{Held, Publishes};
use data::assets::world::doorways::ESCAPE_58_TO_RIDLEY;
use rooms::doors::FadeTime;

const START: Passage = Passage::through(rooms::doors::Door {
    doorway: types::DoorwayId(RIDLEY_TO_ESCAPE_58.0),
    items_dark: rooms::doors::ItemVisibility::Visible,
});

#[test]
fn native_contents_readiness_takes_precedence_over_generic_work_readiness() {
    let published = CutTiming {
        ready: PassageWork::Ready,
        publishes: PassagePublication::Publishes,
    };
    let pending = ContentsWork {
        progress: ContentsProgress::RoomSet,
        ready: PassageWork::Pending,
    };
    assert_eq!(
        published.contents_work(PassageWork::Ready, Some(pending)),
        pending
    );

    let interrupted = CutTiming {
        ready: PassageWork::Pending,
        publishes: PassagePublication::Held,
    };
    assert_eq!(
        interrupted.contents_work(PassageWork::Ready, None),
        ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: PassageWork::Ready
        }
    );
    assert_eq!(
        interrupted.contents_work(PassageWork::Pending, None),
        ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: PassageWork::Pending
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
    let ready = |timing: &mut ReturnTiming, door, doors: &Doors, publication, interrupted_pc| {
        timing
            .at(
                Some(door),
                doors,
                NativeCut {
                    publication,
                    interrupted_pc,
                },
            )
            .ready
            == PassageWork::Ready
    };
    let return_door = RIDLEY_TO_ESCAPE_58;
    let normal = Doors::Passing(START);
    assert!(!ready(&mut timing, return_door, &normal, Held, site));
    assert!(!ready(
        &mut timing,
        ESCAPE_58_TO_RIDLEY,
        &darkening,
        Held,
        site
    ));
    assert!(!ready(
        &mut timing,
        return_door,
        &darkening,
        Held,
        Some(0x0082_da3d)
    ));
    assert!(ready(&mut timing, return_door, &darkening, Held, site));
    let checkpoint = timing;
    assert!(!ready(&mut timing, return_door, &darkening, Held, site));
    assert!(!ready(
        &mut timing,
        return_door,
        &darkening,
        Publishes,
        None
    ));
    assert!(ready(&mut timing, return_door, &darkening, Publishes, None));
    let mut restored = checkpoint;
    assert!(!ready(
        &mut restored,
        return_door,
        &darkening,
        Publishes,
        None
    ));
    assert!(ready(
        &mut restored,
        return_door,
        &darkening,
        Publishes,
        None
    ));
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
    let content = super::super::ordinary::Content {
        appearance: super::super::appearance::Content::from_rom(&movement.rom).unwrap(),
        movement,
    };
    let witnesses = rows.witnesses().unwrap();
    let mut live = super::super::Run::from_record(&seed, &content, &witnesses).unwrap();
    rows.replay(
        Playback::new(seed, controller, 1..=279),
        None,
        |mut restored, turn, _| {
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
        },
    )
    .unwrap();
}
