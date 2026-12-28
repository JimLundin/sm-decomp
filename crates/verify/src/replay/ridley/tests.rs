use super::{RoarActivity, Shows, actual, expected, presentation, seed, tail_segments};
use crate::replay::compare::Observation;
use crate::replay::tests::{Word, filled};
use actors::bosses::ridley::CeresRidley;
use actors::bosses::ridley::baby::BabyFigure;
use actors::bosses::ridley::flyby::FlybyZoom;
use actors::bosses::ridley::phase::{FlightPhase, RidleyPhase};
use actors::bosses::ridley::picture_program::{
    PictureFamily, PictureHold, PictureProgramKind, PictureProgress, RidleyPicture,
    RidleyPictureShow, RidleyPictures, RoarPresence,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::bosses::ridley::waking::RidleyContent;
use core::num::Wrapping;
use types::Pair;
use types::program::{Frames, Program, Step};

#[path = "../../../../clean/actors/tests/ridley_content/mod.rs"]
mod ridley_content;
#[path = "../../../../clean/actors/tests/ridley_fixture/mod.rs"]
mod ridley_fixture;

const RIDLEY_SLOT: usize = 0x0F78 + 2 * 0x40;

const TAKEOFF_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT,
        value: 0xE13F,
    },
    Word {
        offset: RIDLEY_SLOT + 0x0E,
        value: 0x0400,
    },
    Word {
        offset: 0x201E,
        value: 16,
    },
    Word {
        offset: 0x7806,
        value: 0xBF31,
    },
    Word {
        offset: 0x780a,
        value: 0xda7d,
    },
    Word {
        offset: 0x780c,
        value: 7,
    },
];

const FLYING_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT + 0x30,
        value: 0xA354,
    },
    Word {
        offset: RIDLEY_SLOT + 0x1A,
        value: 0xE92F,
    },
    Word {
        offset: RIDLEY_SLOT + 0x1C,
        value: 299,
    },
    Word {
        offset: RIDLEY_SLOT + 0x16,
        value: 0xEA4F,
    },
    Word {
        offset: RIDLEY_SLOT + 0x04,
        value: 0x4000,
    },
    Word {
        offset: RIDLEY_SLOT + 0x34,
        value: 0xFEA0,
    },
    Word {
        offset: 0x7800,
        value: 5,
    },
    Word {
        offset: 0x2014,
        value: 1,
    },
    Word {
        offset: 0x201A,
        value: u16::MAX,
    },
    Word {
        offset: 0x201C,
        value: u16::MAX,
    },
];

const WAITING_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT,
        value: 0xE13F,
    },
    Word {
        offset: RIDLEY_SLOT + 0x02,
        value: 0x0100,
    },
    Word {
        offset: RIDLEY_SLOT + 0x06,
        value: 0x0080,
    },
    Word {
        offset: RIDLEY_SLOT + 0x0E,
        value: 0x0400,
    },
    Word {
        offset: RIDLEY_SLOT + 0x16,
        value: 0xE983,
    },
    Word {
        offset: RIDLEY_SLOT + 0x30,
        value: 0xA377,
    },
    Word {
        offset: RIDLEY_SLOT + 0x3A,
        value: 7,
    },
    Word {
        offset: 0x7806,
        value: 0xBF61 + 16,
    },
    Word {
        offset: 0x7808,
        value: 3,
    },
    Word {
        offset: 0x780a,
        value: 0xda71,
    },
    Word {
        offset: 0x780c,
        value: 1,
    },
    Word {
        offset: 0x8804,
        value: 0x00F0,
    },
    Word {
        offset: 0x8808,
        value: 0x0096,
    },
    Word {
        offset: 0x201E,
        value: 16,
    },
];

const ROAR_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT.strict_add(0x0E),
        value: 0,
    },
    Word {
        offset: RIDLEY_SLOT.strict_add(0x16),
        value: 0xE9E9,
    },
    Word {
        offset: RIDLEY_SLOT.strict_add(0x1A),
        value: 0xE6A2,
    },
    Word {
        offset: RIDLEY_SLOT.strict_add(0x1C),
        value: 90,
    },
    Word {
        offset: RIDLEY_SLOT.strict_add(0x30),
        value: 0xA478,
    },
    Word {
        offset: RIDLEY_SLOT.strict_add(0x3A),
        value: 200,
    },
    Word {
        offset: 0x7804,
        value: 1,
    },
    Word {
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

fn content() -> RidleyContent {
    let position = Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    };
    ridley_content::basic_content(position, position, FlybyZoom::new(256).unwrap())
}

fn long_takeoff() -> Program<PictureFamily> {
    let takeoff = ridley_fixture::rows(PictureProgramKind::Takeoff);
    let longer = Step::Show {
        shows: RidleyPictureShow {
            look: RidleyLook::TakeOff1,
            roaring: RoarPresence::Quiet,
        },
        hold: PictureHold::Timed(Frames::of::<300>()),
    };
    Program(
        takeoff
            .steps()
            .iter()
            .take(2)
            .cloned()
            .chain([longer])
            .chain(takeoff.steps().iter().skip(3).cloned())
            .collect(),
    )
}

#[test]
fn his_take_off_decodes_from_his_slot_and_his_hovers_word() {
    let content = RidleyContent {
        pictures: RidleyPictures::new(
            ridley_fixture::rows(PictureProgramKind::Roar),
            long_takeoff(),
        )
        .unwrap(),
        ..content()
    };
    let wram = filled(0x10000, &[TAKEOFF_WORDS, FLYING_WORDS].concat());
    let flying = seed(&wram, &content).unwrap().unwrap();
    check_flying(&flying, &wram, &content);
    check_takeoff_refusals(&content);
}

fn check_flying(flying: &CeresRidley, wram: &[u8], content: &RidleyContent) {
    assert_eq!(
        flying.ribs.beat,
        actors::bosses::ridley::fight::ribs::RibBeat::Wide
    );
    assert_eq!(flying.ribs.remaining.get(), 7);
    assert_eq!(flying.phase, RidleyPhase::InFlight(FlightPhase::TakingOff));
    assert_eq!(flying.look(content), Some(RidleyLook::TakeOff1));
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
    let fields = expected(wram, content).unwrap();
    let figure = Observation::encoded("ridley.takeoff.figure", &Some(2_usize)).unwrap();
    assert_eq!(fields.iter().find(|&field| field == &figure), Some(&figure));
    let runs = Observation::quantity("ridley.takeoff.runs", 2);
    assert_eq!(fields.iter().find(|&field| field == &runs), Some(&runs));
    assert_eq!(flying.fraction, Pair { x: 0x40, y: 0 });
    assert_eq!(flying.speed.y, Wrapping(-352));
    assert_eq!(flying.hover_runs.get(), 5);
}

fn check_takeoff_refusals(content: &RidleyContent) {
    for subposition in [RIDLEY_SLOT + 0x04, RIDLEY_SLOT + 0x08] {
        let uneven = [Word {
            offset: subposition,
            value: 0x4001,
        }];
        let refused = filled(0x10000, &[TAKEOFF_WORDS, FLYING_WORDS, &uneven].concat());
        assert_eq!(
            seed(&refused, content)
                .ok()
                .map(|found| found.map(|actor| actor.fraction)),
            None
        );
    }
    let both_halves = [Word {
        offset: RIDLEY_SLOT + 0x08,
        value: 0x4000,
    }];
    let even = filled(
        0x10000,
        &[TAKEOFF_WORDS, FLYING_WORDS, &both_halves].concat(),
    );
    assert_eq!(
        seed(&even, content)
            .ok()
            .map(|found| found.map(|actor| actor.fraction)),
        Some(Some(Pair { x: 0x40, y: 0x40 }))
    );
    let past_hold = [Word {
        offset: RIDLEY_SLOT + 0x1C,
        value: 301,
    }];
    let overheld = filled(
        0x10000,
        &[TAKEOFF_WORDS, FLYING_WORDS, &both_halves, &past_hold].concat(),
    );
    assert_eq!(
        seed(&overheld, content)
            .ok()
            .map(|found| found.map(|actor| actor.picture.map(|picture| picture.progress))),
        None
    );
}

const ONE_CURL: &[Word] = &[Word {
    offset: 0x201E,
    value: 24,
}];

const ONE_HOLD: &[Word] = &[Word {
    offset: 0x7808,
    value: 5,
}];

const LONG_ROAR: &[Word] = &[Word {
    offset: RIDLEY_SLOT + 0x1C,
    value: 97,
}];

const REMOVED: &[Word] = &[Word {
    offset: RIDLEY_SLOT,
    value: 0,
}];

const FADING_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT + 0x30,
        value: 0xA3DF,
    },
    Word {
        offset: RIDLEY_SLOT + 0x38,
        value: 3 * 22,
    },
    Word {
        offset: RIDLEY_SLOT + 0x3A,
        value: 1,
    },
];

const TAIL_WORDS: &[Word] = &[
    Word {
        offset: 0x202C + 6 * 0x14,
        value: 0x0120,
    },
    Word {
        offset: 0x202E + 6 * 0x14,
        value: 0x0090,
    },
];

const UNEVEN_FADE: &[Word] = &[Word {
    offset: RIDLEY_SLOT + 0x38,
    value: 3 * 22 + 1,
}];

const QUIET_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT + 0x1C,
        value: 90,
    },
    Word {
        offset: RIDLEY_SLOT + 0x16,
        value: 0xE983,
    },
    Word {
        offset: 0x781E,
        value: 0,
    },
];

const SETTLED_WORDS: &[Word] = &[
    Word {
        offset: RIDLEY_SLOT + 0x1A,
        value: 0xE6AC,
    },
    Word {
        offset: RIDLEY_SLOT + 0x1C,
        value: u16::MAX,
    },
];

fn roaring() -> Vec<Word> {
    [
        WAITING_WORDS,
        FADING_WORDS,
        TAIL_WORDS,
        UNEVEN_FADE,
        ROAR_WORDS,
    ]
    .concat()
}

#[test]
fn ridley_and_the_baby_decode_from_his_slot_and_its_words() {
    let content = content();
    let wram = filled(0x10000, WAITING_WORDS);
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
    check_waiting_fields(&wram, &content);
    check_waiting_refusals(&content);
    check_fading_tail(&content);
    check_roar(&content);
}

fn check_waiting_fields(wram: &[u8], content: &RidleyContent) {
    let fields = expected(wram, content).unwrap();
    assert_eq!(fields.len(), 29);
    let routine = Observation::encoded("ridley.baby.routine", &Some(BabyFigure::Glow(2))).unwrap();
    assert_eq!(
        fields.iter().find(|&field| field == &routine),
        Some(&routine)
    );
    let runs = Observation::quantity("ridley.baby.runs", 3);
    assert_eq!(fields.iter().find(|&field| field == &runs), Some(&runs));
}

fn check_waiting_refusals(content: &RidleyContent) {
    let curled = filled(0x10000, &[WAITING_WORDS, ONE_CURL].concat());
    assert_eq!(
        seed(&curled, content)
            .ok()
            .map(|found| found.map(|actor| actor.curl)),
        None
    );
    let held = filled(0x10000, &[WAITING_WORDS, ONE_HOLD].concat());
    assert_eq!(
        seed(&held, content)
            .ok()
            .map(|found| found.map(|actor| actor.baby.cursor.map(|cursor| cursor.hold))),
        None
    );
}

fn check_roar(content: &RidleyContent) {
    let wram = filled(0x10000, &roaring());
    let ridley = seed(&wram, content).unwrap().unwrap();
    let seen = presentation(&wram, 2, ridley.phase, content).unwrap();
    assert_eq!(ridley.look(content), Some(RidleyLook::Wide));
    assert_eq!(
        ridley.phase,
        RidleyPhase::Roaring {
            wait: actors::bosses::ridley::waking::RoarWait::new(200).unwrap()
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
    let overheld = filled(0x10000, &[roaring().as_slice(), LONG_ROAR].concat());
    assert_eq!(
        seed(&overheld, content)
            .ok()
            .map(|found| found.map(|actor| actor.picture.map(|picture| picture.progress))),
        None
    );
    check_quiet_fields(&ridley, content);
    check_settling(content);
}

fn check_quiet_fields(wide: &CeresRidley, content: &RidleyContent) {
    let wram = filled(0x10000, &[roaring().as_slice(), QUIET_WORDS].concat());
    let fields = expected(&wram, content).unwrap();
    let rest_look = Observation::encoded("ridley.look", &Some(RidleyLook::Rest)).unwrap();
    assert_eq!(
        fields.iter().find(|&field| field == &rest_look),
        Some(&rest_look)
    );
    let quiet = Observation::encoded("ridley.roaring", &RoarActivity::Quiet).unwrap();
    assert_eq!(fields.iter().find(|&field| field == &quiet), Some(&quiet));
    let actual_fields = actual(Some(wide), content).unwrap();
    let wide_look = Observation::encoded("ridley.look", &Some(RidleyLook::Wide)).unwrap();
    assert_eq!(
        actual_fields.iter().find(|&field| field == &wide_look),
        Some(&wide_look)
    );
    let roaring_field = Observation::encoded("ridley.roaring", &RoarActivity::Roaring).unwrap();
    assert_eq!(
        actual_fields.iter().find(|&field| field == &roaring_field),
        Some(&roaring_field)
    );
}

fn check_settling(content: &RidleyContent) {
    let settled = [roaring().as_slice(), QUIET_WORDS, SETTLED_WORDS].concat();
    let wram = filled(0x10000, &settled);
    let seeded_ridley = seed(&wram, content).unwrap().unwrap();
    assert_eq!(
        seeded_ridley.picture,
        Some(RidleyPicture {
            program: PictureProgramKind::Roar,
            progress: PictureProgress::Settled,
        })
    );
    let expected_fields = expected(&wram, content).unwrap();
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
    let removed = filled(0x10000, &[settled.as_slice(), REMOVED].concat());
    assert_eq!(seed(&removed, content).unwrap(), None);
}

fn check_fading_tail(content: &RidleyContent) {
    let fading = filled(0x10000, &[WAITING_WORDS, FADING_WORDS].concat());
    let phase = seed(&fading, content).unwrap().unwrap().phase;
    assert_eq!(phase, RidleyPhase::BodyFading { sets: 3, runs: 1 });
    let trailing = filled(0x10000, &[WAITING_WORDS, FADING_WORDS, TAIL_WORDS].concat());
    let tail = tail_segments(&trailing, phase).unwrap();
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
    let uneven = filled(
        0x10000,
        &[WAITING_WORDS, FADING_WORDS, TAIL_WORDS, UNEVEN_FADE].concat(),
    );
    assert_eq!(
        seed(&uneven, content)
            .ok()
            .map(|found| found.map(|actor| actor.phase)),
        None
    );
}
