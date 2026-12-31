use super::{OpeningReplay, intro, screens, start_opening};
use crate::replay::played;
use game::production::played::front_end::{Actors, Cut, OpeningRules};
use game::production::{AdmissionFault, Production, Rules, SceneContent, SceneFrame};
use game::{IntroState, ModeState};
use projectiles::{ShotSlot, ShotState};
use scenes::flashback::{
    self, BrainPhase, ContactRules, EncounterState, HitThreshold, PriorHits, ShakeBeats,
};
use types::{Parity, Parts};

const MISS: u64 = 2_328;
const FIRST: u64 = 2_329;
const NEXT: u64 = 2_330;
const SECOND: u64 = 2_371;
const THIRD: u64 = 2_569;
const FOURTH: u64 = 2_610;

pub(super) fn one_hit() -> flashback::Rules {
    let reference = flashback::Rules::REFERENCE;
    flashback::Rules {
        contact: ContactRules {
            hits: HitThreshold::new(1).unwrap(),
            ..reference.contact
        },
        ..reference
    }
}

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
    let run = &opening.run.production;
    let art = &opening
        .run
        .admitted
        .scenes
        .actors
        .as_ref()
        .unwrap()
        .encounter;
    let start = IntroState::Flashback(Box::new(encounter(run).clone()));
    Production::admit_scene(
        ModeState::Intro(start),
        SceneContent::Flashback(Box::new(art.clone())),
        Rules {
            flashback,
            ..Rules::default()
        },
    )
    .unwrap()
}

fn missile(run: &Production) -> Option<flashback::RoomPlay> {
    use flashback::{RoomPlay, ShotCandidate, ShotId, ShotKind};
    let actor = &actors(run).rooms.as_ref().unwrap().actor;
    let slot = &actor.shots.slots[ShotSlot::Slot0];
    let body = slot.body()?;
    let projectiles::ShotKind::Missile(_) = body.kind else {
        return None;
    };
    assert_eq!(
        matches!(slot, ShotState::Impact { .. }),
        phase(run) != endured(0)
    );
    Some(RoomPlay {
        samus_x: actor.samus.movement.position.x.pixel(),
        shots: Vec::from([ShotCandidate {
            id: ShotId(0),
            kind: ShotKind::Missile,
            x: std::num::Wrapping(body.centre().x),
        }]),
    })
}

fn parity_before(run: &Production) -> Parity {
    let frames = run.world().frame_clock.unwrap().finished_frames;
    scenes::intro::encounter_parity(played::platform::parity(frames))
}

fn compare_shot(scope: &mut Production, run: &Production, parity: Parity, expected: BrainPhase) {
    use game::production::played::flashback::{Cut, Phase, ReturnDissolve};
    assert_eq!(phase(run), expected);
    let play = missile(run).expect("slot zero carries the missile");
    let input = SceneFrame::Flashback(Cut {
        phase: Phase::Turn(flashback::EncounterTurn {
            play: &play,
            parity,
            dissolve: ReturnDissolve::Continuing,
        }),
        drawing: None,
    });
    let _ = scope.advance(input.into()).unwrap();
    let selected = match &scope.world().mode {
        Some(ModeState::Intro(IntroState::Flashback(state))) => state.brain,
        _ => None,
    };
    assert_eq!(selected.unwrap().phase, expected);
}

fn compare_resume(resumed: &mut Production, live: &Production, input: Cut) {
    let _ = resumed.advance_front_end(input).unwrap();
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
    let mut early = scoped(opening, one_hit());
    let before = parity_before(adjusted);
    let miss = next_input(opening, rows, MISS);
    let _ = adjusted.advance_front_end(miss).unwrap();
    compare_shot(&mut focused, &opening.run.production, before, endured(0));
    compare_shot(&mut early, adjusted, before, endured(0));
    let mut reference_copy = restored(&opening.run.production, adjusted);
    let mut adjusted_copy = restored(adjusted, &opening.run.production);
    let impact = parity_before(adjusted);
    for cut in [FIRST, NEXT] {
        let input = next_input(opening, rows, cut);
        let _ = adjusted.advance_front_end(input).unwrap();
        let reference = &opening.run.production;
        compare_resume(&mut reference_copy, reference, input);
        compare_resume(&mut adjusted_copy, adjusted, input);
        if cut == FIRST {
            assert_eq!(missile(reference), missile(adjusted));
            compare_shot(&mut focused, reference, impact, endured(1));
            compare_shot(&mut early, adjusted, impact, shaking(0));
        }
    }
    assert_eq!(phase(adjusted), shaking(1));
    assert_eq!(phase(&opening.run.production), endured(1));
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
        flashback: one_hit(),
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
        compare_shot(&mut focused, &opening.run.production, before, expected);
        previous = cut;
    }
}
