use super::{RoarActivity, Shows, actual, expected, presentation, seed, tail_segments};
use crate::replay::compare::Observation;
use crate::replay::tests::write_word;
use actors::bosses::ridley::baby::BabyFigure;
use actors::bosses::ridley::flyby::FlybyZoom;
use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
use actors::bosses::ridley::picture_program::{
    PictureHold, PictureProgramKind, PictureProgress, RidleyPicture, RidleyPictures,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::waking::RemainingTurns;
use actors::bosses::ridley::waking::RidleyContent;
use core::num::Wrapping;
use types::Pair;
use types::program::{Frames, Step};

#[path = "../../../../clean/actors/tests/ridley_content/mod.rs"]
mod ridley_content;
#[path = "../../../../clean/actors/tests/ridley_fixture/mod.rs"]
mod ridley_fixture;

const RIDLEY_SLOT: usize = 0x0F78 + 2 * 0x40;

struct WordWrite {
    offset: usize,
    value: u16,
}

const TAKEOFF_WORDS: &[WordWrite] = &[
    WordWrite {
        offset: RIDLEY_SLOT,
        value: 0xE13F,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x0E,
        value: 0x0400,
    },
    WordWrite {
        offset: 0x201E,
        value: 16,
    },
    WordWrite {
        offset: 0x7806,
        value: 0xBF31,
    },
    WordWrite {
        offset: 0x780a,
        value: 0xda7d,
    },
    WordWrite {
        offset: 0x780c,
        value: 7,
    },
];

const WAITING_WORDS: &[WordWrite] = &[
    WordWrite {
        offset: RIDLEY_SLOT,
        value: 0xE13F,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x02,
        value: 0x0100,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x06,
        value: 0x0080,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x0E,
        value: 0x0400,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x16,
        value: 0xE983,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x30,
        value: 0xA377,
    },
    WordWrite {
        offset: RIDLEY_SLOT + 0x3A,
        value: 7,
    },
    WordWrite {
        offset: 0x7806,
        value: 0xBF61 + 16,
    },
    WordWrite {
        offset: 0x7808,
        value: 3,
    },
    WordWrite {
        offset: 0x780a,
        value: 0xda71,
    },
    WordWrite {
        offset: 0x780c,
        value: 1,
    },
    WordWrite {
        offset: 0x8804,
        value: 0x00F0,
    },
    WordWrite {
        offset: 0x8808,
        value: 0x0096,
    },
    WordWrite {
        offset: 0x201E,
        value: 16,
    },
];

const ROAR_WORDS: &[WordWrite] = &[
    WordWrite {
        offset: RIDLEY_SLOT.strict_add(0x0E),
        value: 0,
    },
    WordWrite {
        offset: RIDLEY_SLOT.strict_add(0x16),
        value: 0xE9E9,
    },
    WordWrite {
        offset: RIDLEY_SLOT.strict_add(0x1A),
        value: 0xE6A2,
    },
    WordWrite {
        offset: RIDLEY_SLOT.strict_add(0x1C),
        value: 90,
    },
    WordWrite {
        offset: RIDLEY_SLOT.strict_add(0x30),
        value: 0xA478,
    },
    WordWrite {
        offset: RIDLEY_SLOT.strict_add(0x3A),
        value: 200,
    },
    WordWrite {
        offset: 0x7804,
        value: 1,
    },
    WordWrite {
        offset: 0x781E,
        value: 0x59,
    },
];

fn timed_hold(progress: PictureProgress) -> Option<u16> {
    match progress {
        PictureProgress::Timed(cursor) => Some(cursor.hold.get()),
        PictureProgress::Settled => None,
    }
}

fn write_words(wram: &mut [u8], words: &[WordWrite]) {
    for word in words {
        write_word(wram, word.offset, word.value);
    }
}

fn content() -> RidleyContent {
    let position = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
    ridley_content::basic_content(position, position, FlybyZoom::new(256).unwrap())
}

#[test]
fn his_take_off_decodes_from_his_slot_and_his_hovers_word() {
    let content = takeoff_content();
    let mut wram = takeoff_wram();
    let flying = seed(&wram, &content).unwrap().unwrap();
    assert_eq!(
        flying.ribs.beat,
        actors::bosses::ridley::fight::ribs::RibBeat::Wide
    );
    assert_eq!(flying.ribs.remaining.get(), 7);
    assert_eq!(flying.phase, RidleyPhase::InFlight(FlightPhase::TakingOff));
    assert_eq!(flying.look(&content), Some(RidleyLook::TakeOff1));
    assert_eq!(
        flying.picture.map(|picture| picture.program),
        Some(PictureProgramKind::Takeoff)
    );
    assert_eq!(
        flying
            .picture
            .and_then(|picture| timed_hold(picture.progress)),
        Some(299)
    );
    let fields = expected(&wram, &content).unwrap();
    let figure = Observation::encoded("ridley.takeoff.figure", &Some(2_usize)).unwrap();
    assert_eq!(fields.iter().find(|&field| field == &figure), Some(&figure));
    let runs = Observation::quantity("ridley.takeoff.runs", 2);
    assert_eq!(fields.iter().find(|&field| field == &runs), Some(&runs));
    assert_eq!(flying.fraction, Pair { x: 0x40, y: 0 });
    assert_eq!(flying.speed.y, Wrapping(-352));
    assert_eq!(flying.hover_runs.get(), 5);
    check_takeoff_refusals(&mut wram, &content);
}

fn takeoff_content() -> RidleyContent {
    let mut takeoff = ridley_fixture::rows(PictureProgramKind::Takeoff);
    let hold = takeoff
        .steps_mut()
        .get_mut(2)
        .and_then(|step| match step {
            Step::Show { hold, .. } => Some(hold),
            Step::Goto(_)
            | Step::Repeat { .. }
            | Step::Signal(_)
            | Step::Spawn(_)
            | Step::Family(_)
            | Step::End => None,
        })
        .expect("second takeoff show");
    *hold = PictureHold::Timed(Frames::of::<300>());
    RidleyContent {
        pictures: RidleyPictures::new(ridley_fixture::rows(PictureProgramKind::Roar), takeoff)
            .unwrap(),
        ..content()
    }
}

fn waiting_wram() -> Vec<u8> {
    WAITING_WORDS
        .iter()
        .fold(
            crate::replay::tests::FixtureWram::from_bytes(Vec::from_iter(std::iter::repeat_n(
                0, 0x10000,
            ))),
            |wram, word| wram.word(word.offset, word.value),
        )
        .bytes()
}

fn takeoff_wram() -> Vec<u8> {
    let slot = RIDLEY_SLOT;
    TAKEOFF_WORDS
        .iter()
        .fold(
            crate::replay::tests::FixtureWram::from_bytes(Vec::from_iter(std::iter::repeat_n(
                0, 0x10000,
            ))),
            |wram, word| wram.word(word.offset, word.value),
        )
        .word(slot + 0x30, 0xA354)
        .word(slot + 0x1A, 0xE92F)
        .word(slot + 0x1C, 299)
        .word(slot + 0x16, 0xEA4F)
        .word(slot + 0x04, 0x4000)
        .word(slot + 0x34, 0xFEA0)
        .word(0x7800, 5)
        .word(0x2014, 1)
        .word(0x201A, u16::MAX)
        .word(0x201C, u16::MAX)
        .bytes()
}

fn check_takeoff_refusals(wram: &mut [u8], content: &RidleyContent) {
    let slot = RIDLEY_SLOT;
    for subposition in [slot + 0x04, slot + 0x08] {
        write_word(wram, subposition, 0x4001);
        assert_eq!(
            seed(wram, content)
                .ok()
                .map(|found| found.map(|actor| actor.fraction)),
            None
        );
        write_word(wram, subposition, 0x4000);
    }
    assert_eq!(
        seed(wram, content)
            .ok()
            .map(|found| found.map(|actor| actor.fraction)),
        Some(Some(Pair { x: 0x40, y: 0x40 }))
    );
    write_word(wram, slot + 0x1C, 301);
    assert_eq!(
        seed(wram, content)
            .ok()
            .map(|found| found.map(|actor| actor.picture.map(|picture| picture.progress))),
        None
    );
}

#[test]
fn ridley_and_the_baby_decode_from_his_slot_and_its_words() {
    let content = content();
    let mut wram = waiting_wram();
    let ridley = seed(&wram, &content).unwrap().unwrap();
    let seen = presentation(&wram, 2, ridley.phase, &content).unwrap();
    assert_eq!(
        ridley.ribs,
        actors::bosses::ridley::fight::ribs::FightRibs::PLACED
    );
    assert_eq!(
        ridley.phase,
        RidleyPhase::Waiting {
            wait: actors::bosses::ridley::wait::RidleyWait::new(7).unwrap()
        }
    );
    assert_eq!(
        ridley.baby.showing(&content.baby_program).unwrap().figure,
        BabyFigure::Glow(2)
    );
    assert_eq!(ridley.baby.cursor.unwrap().hold.get(), 2);
    assert_eq!(seen.flags, Shows::of(&ridley, &content));
    assert_eq!(ridley.curl.get(), 16);
    let tail = tail_segments(&wram, ridley.phase).unwrap();
    assert_eq!(tail, [None; 7]);
    let fields = expected(&wram, &content).unwrap();
    assert_eq!(fields.len(), 29);
    let routine = Observation::encoded("ridley.baby.routine", &Some(BabyFigure::Glow(2))).unwrap();
    assert_eq!(
        fields.iter().find(|&field| field == &routine),
        Some(&routine)
    );
    let runs = Observation::quantity("ridley.baby.runs", 3);
    assert_eq!(fields.iter().find(|&field| field == &runs), Some(&runs));
    check_refused_words(&mut wram, &content);
}

fn check_refused_words(wram: &mut [u8], content: &RidleyContent) {
    let slot = RIDLEY_SLOT;
    write_word(wram, 0x201E, 24);
    assert_eq!(
        seed(wram, content)
            .ok()
            .map(|found| found.map(|actor| actor.curl)),
        None
    );
    write_word(wram, 0x201E, 16);
    write_word(wram, 0x7808, 5);
    assert_eq!(
        seed(wram, content)
            .ok()
            .map(|found| found.map(|actor| actor.baby.cursor.map(|cursor| cursor.hold))),
        None
    );
    write_word(wram, 0x7808, 3);

    check_fading_tail(wram, slot, content);

    check_roar(wram, content);
}

fn check_roar(wram: &mut [u8], content: &RidleyContent) {
    let slot = RIDLEY_SLOT;
    write_words(wram, ROAR_WORDS);
    let ridley = seed(wram, content).unwrap().unwrap();
    let seen = presentation(wram, 2, ridley.phase, content).unwrap();
    assert_eq!(ridley.look(content), Some(RidleyLook::Wide));
    assert_eq!(
        ridley.phase,
        RidleyPhase::Roaring {
            wait: RemainingTurns::new(200).unwrap()
        }
    );
    assert_eq!(
        ridley.picture.map(|picture| picture.program),
        Some(PictureProgramKind::Roar)
    );
    assert_eq!(
        ridley
            .picture
            .and_then(|picture| timed_hold(picture.progress)),
        Some(90)
    );
    assert_eq!(seen.flags, Shows::of(&ridley, content));
    assert_eq!(seen.picture.unwrap().runs, Some(7));
    write_word(wram, slot.strict_add(0x1C), 97);
    assert_eq!(
        seed(wram, content)
            .ok()
            .map(|found| found.map(|actor| actor.picture.map(|picture| picture.progress))),
        None
    );
    check_quiet_roar(wram, content, &ridley);
}

fn check_quiet_roar(
    wram: &mut [u8],
    content: &RidleyContent,
    ridley: &actors::bosses::ridley::CeresRidley,
) {
    let slot = RIDLEY_SLOT;
    write_word(wram, slot.strict_add(0x1C), 90);
    write_word(wram, slot.strict_add(0x16), 0xE983);
    write_word(wram, 0x781E, 0);
    let fields = expected(wram, content).unwrap();
    let rest_look = Observation::encoded("ridley.look", &Some(RidleyLook::Rest)).unwrap();
    assert_eq!(
        fields.iter().find(|&field| field == &rest_look),
        Some(&rest_look)
    );
    let quiet = Observation::encoded("ridley.roaring", &RoarActivity::Quiet).unwrap();
    assert_eq!(fields.iter().find(|&field| field == &quiet), Some(&quiet));
    let actual_fields = actual(Some(ridley), content).unwrap();
    let wide_look = Observation::encoded("ridley.look", &Some(RidleyLook::Wide)).unwrap();
    assert_eq!(
        actual_fields.iter().find(|&field| field == &wide_look),
        Some(&wide_look)
    );
    let roaring = Observation::encoded("ridley.roaring", &RoarActivity::Roaring).unwrap();
    assert_eq!(
        actual_fields.iter().find(|&field| field == &roaring),
        Some(&roaring)
    );
    check_settled_roar(wram, content);
}

fn check_settled_roar(wram: &mut [u8], content: &RidleyContent) {
    let slot = RIDLEY_SLOT;
    write_word(wram, slot.strict_add(0x1A), 0xE6AC);
    write_word(wram, slot.strict_add(0x1C), u16::MAX);
    let seeded_ridley = seed(wram, content).unwrap().unwrap();
    assert_eq!(
        seeded_ridley.picture,
        Some(RidleyPicture {
            program: PictureProgramKind::Roar,
            progress: PictureProgress::Settled,
        })
    );
    let expected_fields = expected(wram, content).unwrap();
    let figure = Observation::encoded("ridley.figure", &Some(5_usize)).unwrap();
    assert_eq!(
        expected_fields.iter().find(|&field| field == &figure),
        Some(&figure)
    );
    let runs = Observation::quantity("ridley.figure.runs", 0);
    assert_eq!(
        expected_fields.iter().find(|&field| field == &runs),
        Some(&runs)
    );

    write_word(wram, slot, 0);
    assert_eq!(seed(wram, content).unwrap(), None);
}

fn check_fading_tail(wram: &mut [u8], slot: usize, content: &RidleyContent) {
    write_word(wram, slot.checked_add(0x30).unwrap(), 0xA3DF);
    write_word(wram, slot.checked_add(0x38).unwrap(), 3 * 22);
    write_word(wram, slot.checked_add(0x3A).unwrap(), 1);
    let phase = seed(wram, content).unwrap().unwrap().phase;
    assert_eq!(phase, RidleyPhase::BodyFading { sets: 3, runs: 1 });
    write_word(wram, 0x202C + 6 * 0x14, 0x0120);
    write_word(wram, 0x202E + 6 * 0x14, 0x0090);
    let tail = tail_segments(wram, phase).unwrap();
    assert_eq!(
        tail.get(6),
        Some(&Some(Pair {
            x: Wrapping(0x0120),
            y: Wrapping(0x0090),
        }))
    );
    assert_eq!(
        tail.first(),
        Some(&Some(Pair {
            x: Wrapping(0),
            y: Wrapping(0)
        }))
    );
    write_word(wram, slot.checked_add(0x38).unwrap(), 3 * 22 + 1);
    assert_eq!(
        seed(wram, content)
            .ok()
            .map(|found| found.map(|actor| actor.phase)),
        None
    );
}
