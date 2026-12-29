#![cfg(test)]

use crate::replay::played::{rows::Playback, seed_controller, tests::RoomFixture};

use super::{
    ContentsProgress, ContentsWork, CutTiming, Doors, Passage, PassagePublication, PassageTiming,
    PassageWork, Phase, RIDLEY_TO_ESCAPE_58, ReturnTiming, WorkStart,
};
use PassagePublication::{Held, Publishes};
use data::assets::world::doorways::ESCAPE_58_TO_RIDLEY;
use rooms::doors::{FadeTime, LAST_ARRIVING};

const CONTENTS_ROW: &str = "chain-any-0005-E06B";

#[test]
fn a_published_slide_and_an_interrupted_music_transfer_hold_room_work() {
    let timing = PassageTiming {
        room_set: 12,
        population: 14,
        ready: 17,
        slide_end: 29,
        enemy_sheets: None,
        shaft_effects: None,
        service: Some(33..38),
        early_fade: ::std::vec::Vec::from([3]),
    };
    check_work_start(&timing);
    check_contents(&timing);
    check_timing_validity(timing);
}

fn check_work_start(timing: &PassageTiming) {
    assert_eq!(timing.work_start(11, WorkStart::Began), WorkStart::Began);
    assert_eq!(
        timing.work_start(29, WorkStart::Began),
        WorkStart::Continues
    );
    assert_eq!(
        timing.work_start(33, WorkStart::Began),
        WorkStart::Continues
    );
    assert_eq!(
        timing.work_start(37, WorkStart::Continues),
        WorkStart::Continues
    );
    assert_eq!(
        timing.work_start(38, WorkStart::Continues),
        WorkStart::Began
    );
}

fn check_contents(timing: &PassageTiming) {
    assert_eq!(timing.contents(11).progress, ContentsProgress::BeforeSet);
    assert_eq!(timing.contents(12).progress, ContentsProgress::RoomSet);
    assert_eq!(
        timing.contents(14),
        ContentsWork {
            progress: ContentsProgress::Population,
            ready: PassageWork::Pending
        }
    );
    assert_eq!(timing.contents(17).ready, PassageWork::Ready);
}

fn check_timing_validity(timing: PassageTiming) {
    let empty_service = PassageTiming {
        service: Some(30..30),
        ..timing.clone()
    };
    let premature_service = PassageTiming {
        service: Some(29..34),
        ..empty_service.clone()
    };
    let no_service = PassageTiming {
        service: None,
        ..premature_service.clone()
    };
    let [repeated_fade, late_fade, early_ready] = misplaced_fades(&no_service);
    let refused: Vec<PassageTiming> = [timing, no_service]
        .into_iter()
        .filter(|valid| !valid.is_valid())
        .collect();
    assert_eq!(refused, []);
    let accepted: Vec<PassageTiming> = [
        empty_service,
        premature_service,
        repeated_fade,
        late_fade,
        early_ready,
    ]
    .into_iter()
    .filter(PassageTiming::is_valid)
    .collect();
    assert_eq!(accepted, []);
}

fn misplaced_fades(no_service: &PassageTiming) -> [PassageTiming; 3] {
    let repeated_fade = PassageTiming {
        early_fade: ::std::vec::Vec::from([3, 3]),
        ..no_service.clone()
    };
    let late_fade = PassageTiming {
        early_fade: ::std::vec::Vec::from([12]),
        ..no_service.clone()
    };
    let early_ready = PassageTiming {
        ready: 13,
        early_fade: ::std::vec::Vec::new(),
        ..no_service.clone()
    };
    [repeated_fade, late_fade, early_ready]
}

const START: Passage = Passage::through(rooms::doors::Door {
    doorway: RIDLEY_TO_ESCAPE_58,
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
    use PassageWork::{Pending, Ready};
    let mut timing = ReturnTiming::default();
    let darkening = Doors::Passing(Passage {
        phase: Phase::Darkening(FadeTime::START),
        ..START
    });
    let normal = Doors::Passing(START);
    let start_door = START.door;
    let other = Doors::Passing(Passage {
        phase: Phase::Darkening(FadeTime::START),
        door: rooms::doors::Door {
            doorway: ESCAPE_58_TO_RIDLEY,
            ..start_door
        },
        ..START
    });
    assert_eq!(timing.at(&normal, Held, Ready).ready, Pending);
    assert_eq!(timing.at(&other, Held, Ready).ready, Pending);
    assert_eq!(timing.at(&darkening, Held, Pending).ready, Pending);
    assert_eq!(timing.at(&darkening, Held, Ready).ready, Ready);
    let mut restored = timing;
    assert_eq!(timing.at(&darkening, Held, Ready).ready, Pending);
    for seen in [&mut timing, &mut restored] {
        assert_eq!(seen.at(&darkening, Publishes, Pending).ready, Pending);
        assert_eq!(seen.at(&darkening, Publishes, Pending).ready, Ready);
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn the_room_set_checkpoint_keeps_population_placement_pending() {
    let fixture = RoomFixture::load().unwrap();
    let (mut live, mut rows, seed) = fixture.start(CONTENTS_ROW, 0).unwrap();
    let controller = seed_controller(&seed).unwrap();
    let _ = rows
        .replay(
            Playback::new(seed, controller, 1..=279),
            None,
            |mut restored, turn, _| {
                let live_output = turn.advance(&mut live)?;
                if let Some(replayed) = restored.as_mut() {
                    turn.check_continuation(replayed, &live, &live_output)?;
                }
                if (178..=186).contains(&turn.cut) {
                    check_contents_opportunities(turn.cut, &live_output.outputs.doors.contents);
                }
                match turn.cut {
                    179 => {
                        let replayed = live.restore_room(turn.cut)?;
                        check_room_set(&replayed.view().unwrap().state.passage.doors);
                        restored = Some(replayed);
                    }
                    186 => check_population_pending(&live.view().unwrap().state.passage.doors),
                    _ => {}
                }
                Ok(restored)
            },
        )
        .unwrap();
}

fn check_contents_opportunities(cut: u64, contents: &[rooms::doors::ContentsOpportunity]) {
    use rooms::doors::ContentsOpportunity::{Population, RoomSet};
    let expected = match cut {
        179 => [RoomSet].as_slice(),
        184 => [Population].as_slice(),
        _ => &[],
    };
    assert_eq!(contents, expected, "cut {cut}");
}

fn check_room_set(doors: &Doors) {
    assert_eq!(
        passage(doors).map(|passage| passage.contents),
        Some(ContentsProgress::RoomSet)
    );
}

fn check_population_pending(doors: &Doors) {
    assert_eq!(
        passage(doors).and_then(|passage| arriving_frames(passage.phase)),
        Some(rooms::doors::WorkFrames::HIGHEST)
    );
    assert_eq!(
        passage(doors).map(|passage| passage.contents),
        Some(ContentsProgress::Population)
    );
}

const fn passage(doors: &Doors) -> Option<&Passage> {
    match doors {
        Doors::Passing(passage) => Some(passage),
        Doors::Play => None,
    }
}

const fn arriving_frames(phase: Phase) -> Option<rooms::doors::WorkFrames<LAST_ARRIVING>> {
    match phase {
        Phase::Arriving { n, .. } => Some(n),
        Phase::BeforeTheSlide(_)
        | Phase::Brightening(_)
        | Phase::Darkening(_)
        | Phase::Landing(_)
        | Phase::Music { .. }
        | Phase::Quieting { .. }
        | Phase::Squaring => None,
    }
}

struct VentPopulationCase {
    archive: &'static str,
    loaded_cut: u64,
    placement_cut: u64,
    pending_draws: u16,
    replay_end: u64,
}

const VENT_POPULATIONS: &[VentPopulationCase] = &[
    VentPopulationCase {
        archive: "chain-any-0008-E021",
        loaded_cut: 154,
        placement_cut: 180,
        pending_draws: 5,
        replay_end: 263,
    },
    VentPopulationCase {
        archive: "chain-any-0009-DFD7",
        loaded_cut: 221,
        placement_cut: 247,
        pending_draws: 11,
        replay_end: 330,
    },
    VentPopulationCase {
        archive: "chain-any-0010-DF8D",
        loaded_cut: 169,
        placement_cut: 225,
        pending_draws: 11,
        replay_end: 278,
    },
];

#[test]
#[ignore = "pinned record cache and player ROM"]
fn each_vent_population_spends_its_pending_draws_once() -> Result<(), crate::replay::result::Outcome>
{
    let fixture = RoomFixture::load()?;
    for case in VENT_POPULATIONS {
        check_vent(&fixture, case)?;
    }
    Ok(())
}

fn check_vent(
    fixture: &RoomFixture,
    case: &VentPopulationCase,
) -> Result<(), crate::replay::result::Outcome> {
    let (mut live, mut rows, seed) = fixture.start(case.archive, 0)?;
    let controller = seed_controller(&seed)?;
    rows.replay(
        Playback::new(seed, controller, 1..=case.replay_end),
        (),
        |(), turn, _| case.check_turn(&mut live, &turn),
    )?;
    Ok(())
}

impl VentPopulationCase {
    fn check_turn(
        &self,
        live: &mut crate::replay::played::Run,
        turn: &crate::replay::played::rows::Turn<'_>,
    ) -> Result<(), crate::replay::result::Outcome> {
        let &Self {
            archive: row,
            loaded_cut: loaded,
            placement_cut: placement,
            pending_draws: count,
            ..
        } = self;
        let output = if turn.cut == placement {
            turn.advance_checked(live)?
        } else {
            turn.advance(live)?.outputs
        };
        let pending = match &live.view()?.state.passage.doors {
            Doors::Passing(passage) => passage.pending_draws,
            Doors::Play => 0,
        };
        assert_eq!(
            output.doors.load.is_some(),
            turn.cut == loaded,
            "{row} cut {}",
            turn.cut
        );
        let expected = self.pending_at(turn.cut);
        let spent = if turn.cut == placement { count } else { 0 };
        assert_eq!(
            (pending, output.doors.population_draws),
            (expected, spent),
            "{row} cut {}",
            turn.cut
        );
        Ok(())
    }

    fn pending_at(&self, cut: u64) -> u16 {
        if (self.loaded_cut..self.placement_cut).contains(&cut) {
            self.pending_draws
        } else {
            0
        }
    }
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn an_unlisted_passage_has_no_default_timing() {
    use crate::replay::result::Outcome;
    let fixture = RoomFixture::load().unwrap();
    let (seeded, mut rows, seed) = fixture.start(CONTENTS_ROW, 0).unwrap();
    let mut witnesses = seeded.witnesses.as_ref().clone();
    let _ = witnesses.passages.remove(CONTENTS_ROW);
    let mut live = crate::replay::played::Run {
        witnesses: std::rc::Rc::new(witnesses),
        ..seeded
    };
    let controller = seed_controller(&seed).unwrap();
    let result = rows.replay(
        Playback::new(seed, controller, 1..=95),
        (),
        |(), turn, _| turn.advance(&mut live).map(|_| ()),
    );
    assert_eq!(
        result,
        Err(Outcome::Unsupported {
            cut: Some(95),
            dependency: format!("passage work timing for {CONTENTS_ROW}"),
        })
    );
}
