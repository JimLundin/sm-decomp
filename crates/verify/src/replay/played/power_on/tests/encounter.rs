use super::{OpeningReplay, intro, screens, start_opening};
use crate::replay::played::{self, tests::one_hit_flashback};
use game::production::played::front_end::{Actors, Cut, OpeningRules};
use game::production::{AdmissionFault, Production, Rules, SceneContent, SceneFrame};
use game::{IntroState, ModeState};
use projectiles::{ShotSlot, ShotState};
use scenes::flashback::{self, BrainPhase, EncounterState, HitThreshold, PriorHits, ShakeBeats};
use types::{Parity, Parts};

const MISS: u64 = 2_328;
const FIRST: u64 = 2_329;
const NEXT: u64 = 2_330;
const SECOND: u64 = 2_371;
const THIRD: u64 = 2_569;
const FOURTH: u64 = 2_610;

fn actors(run: &Production) -> &Actors {
    let opening = screens(run.front_end().unwrap()).unwrap();
    &intro(opening).unwrap().actors
}

fn encounter(run: &Production) -> &EncounterState {
    &actors(run).battle.as_ref().unwrap().encounter
}

fn phase(run: &Production) -> BrainPhase {
    encounter(run).brain.unwrap().phase
}

fn endured(hits: u8) -> BrainPhase {
    BrainPhase::Endures {
        hits: PriorHits(hits),
    }
}

fn shaking(elapsed: u16) -> BrainPhase {
    BrainPhase::Shaking {
        elapsed: ShakeBeats(elapsed),
    }
}

fn next_input(opening: &mut OpeningReplay<'_>, rows: &mut played::rows::Rows, cut: u64) -> Cut {
    opening.advance(rows.record(cut).unwrap(), cut)
}

fn restored(run: &Production, other: &Production) -> Production {
    let saved = run.save().unwrap();
    let foreign = other.save().unwrap();
    assert_eq!(
        run.restore_from(&foreign).err(),
        Some(AdmissionFault::RulesChanged)
    );
    assert!(run.save().unwrap().eq(&saved), "mismatch changed this run");
    run.restore_from(&saved).unwrap()
}

fn scoped(opening: &OpeningReplay<'_>, flashback: flashback::Rules) -> Production {
    let actors = opening.run.admitted.scenes.actors.as_ref().unwrap();
    let start = IntroState::Flashback(Box::new(encounter(&opening.run.production).clone()));
    Production::admit_scene(
        ModeState::Intro(start),
        SceneContent::Flashback(Box::new(actors.encounter.clone())),
        Rules {
            flashback,
            ..Rules::default()
        },
    )
    .unwrap()
}

fn room_play(run: &Production, cut: u64) -> Option<flashback::RoomPlay> {
    use flashback::{RoomPlay, ShotCandidate, ShotId, ShotKind};
    let actor = &actors(run).rooms.as_ref().unwrap().actor;
    let samus_x = actor.samus.movement.position.x.pixel();
    if cut == NEXT {
        return Some(RoomPlay {
            samus_x,
            shots: Vec::new(),
        });
    }
    let slot = &actor.shots.slots[ShotSlot::Slot0];
    let body = slot.body()?;
    let projectiles::ShotKind::Missile(_) = body.kind else {
        return None;
    };
    assert_eq!(matches!(slot, ShotState::Impact { .. }), cut != MISS);
    Some(RoomPlay {
        samus_x,
        shots: Vec::from([ShotCandidate {
            id: ShotId(0),
            kind: ShotKind::Missile,
            x: std::num::Wrapping(body.centre().x),
        }]),
    })
}

fn parity_before(run: &Production) -> Parity {
    let frames = run.frame_clock().unwrap().finished_frames;
    scenes::intro::encounter_parity(played::platform::parity(frames))
}

fn turn(play: &flashback::RoomPlay, parity: Parity) -> SceneFrame<'_> {
    use game::production::played::flashback::{Cut, Phase, ReturnDissolve};
    SceneFrame::Flashback(Cut {
        phase: Phase::Turn(flashback::EncounterTurn {
            play,
            parity,
            dissolve: ReturnDissolve::Continuing,
        }),
        drawing: None,
    })
}

fn compare_turn(
    scope: &mut Production,
    run: &Production,
    input: SceneFrame<'_>,
    expected: BrainPhase,
) {
    assert_eq!(phase(run), expected);
    let _ = scope.advance(input.into()).unwrap();
    let selected = match &scope.composed().unwrap().mode {
        Some(ModeState::Intro(IntroState::Flashback(state))) => state.brain,
        _ => None,
    };
    assert_eq!(selected.unwrap().phase, expected);
}

fn compare_resume(resumed: &mut Production, live: &Production, input: SceneFrame<'_>) {
    let _ = resumed.advance(input.into()).unwrap();
    assert!(
        (*resumed).eq(live),
        "restored fight disagrees with uninterrupted play"
    );
}

fn check_impact(
    opening: &mut OpeningReplay<'_>,
    rows: &mut played::rows::Rows,
    adjusted: &mut Production,
) -> Production {
    let mut focused = scoped(opening, flashback::Rules::REFERENCE);
    let mut early = scoped(opening, one_hit_flashback());
    let before = parity_before(adjusted);
    let miss = next_input(opening, rows, MISS);
    let _ = adjusted.advance_front_end(miss).unwrap();
    let initial = &opening.run.production;
    let flying = room_play(initial, MISS).unwrap();
    assert_eq!(room_play(adjusted, MISS).unwrap(), flying);
    compare_turn(&mut focused, initial, turn(&flying, before), endured(0));
    compare_turn(&mut early, adjusted, turn(&flying, before), endured(0));
    let mut reference_copy = restored(initial, adjusted);
    let mut adjusted_copy = restored(adjusted, initial);
    let mut focused_copy = restored(&focused, &early);
    let mut early_copy = restored(&early, &focused);
    for cut in [FIRST, NEXT] {
        let elapsed = u16::from(cut == NEXT);
        let parity = parity_before(adjusted);
        let input = next_input(opening, rows, cut);
        let _ = adjusted.advance_front_end(input).unwrap();
        let reference = &opening.run.production;
        let play = room_play(reference, cut).unwrap();
        assert_eq!(room_play(adjusted, cut).unwrap(), play);
        let beat = turn(&play, parity);
        compare_turn(&mut focused, reference, beat, endured(1));
        compare_turn(&mut early, adjusted, beat, shaking(elapsed));
        compare_resume(&mut reference_copy, reference, SceneFrame::FrontEnd(input));
        compare_resume(&mut adjusted_copy, adjusted, SceneFrame::FrontEnd(input));
        compare_resume(&mut focused_copy, &focused, beat);
        compare_resume(&mut early_copy, &early, beat);
    }
    focused
}

#[test]
fn zero_hits_is_not_a_flashback_threshold() {
    assert_eq!(HitThreshold::new(0), None);
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn power_on_uses_the_selected_flashback_threshold() {
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources).unwrap();
    let mut rows = played::open_rows(&sources, &lock, "any-power-on").unwrap();
    let opened = played::ordinary::Content::with_intro(&sources.rom).unwrap();
    let mut opening = start_opening(&opened.content, opened.intro, &mut rows);
    let rules = OpeningRules {
        flashback: one_hit_flashback(),
        ..OpeningRules::REFERENCE
    };
    let mut adjusted = Production::start(&opened.content.assets, rules).unwrap();
    for cut in 1..MISS {
        let input = next_input(&mut opening, &mut rows, cut);
        let _ = adjusted.advance_front_end(input).unwrap();
    }
    let mut focused = check_impact(&mut opening, &mut rows, &mut adjusted);
    let mut previous = NEXT;
    for (cut, hits) in [(SECOND, 1), (THIRD, 2), (FOURTH, 3)] {
        opening.play_cuts(&mut rows, previous + 1..=cut - 1);
        assert_eq!(phase(&opening.run.production), endured(hits));
        let before = parity_before(&opening.run.production);
        let _ = next_input(&mut opening, &mut rows, cut);
        let expected = if cut == FOURTH {
            shaking(0)
        } else {
            endured(hits + 1)
        };
        let reference = &opening.run.production;
        let play = room_play(reference, cut).unwrap();
        compare_turn(&mut focused, reference, turn(&play, before), expected);
        previous = cut;
    }
}
