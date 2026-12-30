use super::{
    BRAIN, LARGE, Lorom, PROGRAM_BANK, RETURN, RING, Refused, RingLook, RingMotion, RomAddress,
    SMALL, Scene, Step, StepIndex, Why, load,
};
use crate::rom::{TestPatch, patched_image};

fn loop_start(step: Option<&Step<types::program::clip::Clip<RingLook>>>) -> Option<&StepIndex> {
    match step {
        Some(Step::Goto(first)) => Some(first),
        _ => None,
    }
}

fn ring_motion(step: Option<&Step<types::program::clip::Clip<RingLook>>>) -> Option<RingMotion> {
    match step {
        Some(Step::Show { shows, .. }) => Some(shows.motion),
        _ => None,
    }
}

fn change_word(rom: &[u8], at: u16, value: u16) -> Result<Scene, Refused> {
    let changed = patched_image(
        rom,
        &[TestPatch::words(
            RomAddress::new(PROGRAM_BANK, at),
            &[value],
        )],
    );
    load(Lorom::new(&changed))
}

struct ClipCase {
    span: std::ops::Range<u16>,
    record: &'static str,
}
const RING_CASE: ClipCase = ClipCase {
    span: RING.span,
    record: "flashback ring",
};
const CLIP_CASES: [ClipCase; 5] = [
    ClipCase {
        span: BRAIN.span,
        record: "flashback brain",
    },
    ClipCase {
        span: RETURN.span,
        record: "flashback returning brain",
    },
    RING_CASE,
    ClipCase {
        span: SMALL.span,
        record: "flashback small burst",
    },
    ClipCase {
        span: LARGE.span,
        record: "flashback large burst",
    },
];

fn check_scene_motion(scene: &Scene) {
    let ring = &scene.scene.ring;
    let first = loop_start(ring.steps().last())
        .copied()
        .expect("missing movement loop");
    assert_eq!(ring_motion(ring.step(first)), Some(RingMotion::Moving));
    assert_eq!(
        ring_motion(ring.step(StepIndex(first.0.strict_sub(1)))),
        Some(RingMotion::Forming)
    );
    for burst in [&scene.scene.small_burst, &scene.scene.large_burst] {
        assert!(matches!(
            burst.steps(),
            [
                Step::Show { shows: Some(_), .. },
                ..,
                Step::Show { shows: None, .. },
                Step::Goto(StepIndex(0))
            ]
        ));
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn each_picture_list_checks_its_own_shows_and_back_edge() {
    let rom = crate::rom::test_image();
    let scene = load(Lorom::new(&rom)).unwrap();
    for case in CLIP_CASES {
        let span = case.span;
        assert_eq!(
            change_word(&rom, span.start, 0).err(),
            Some(Refused::new(case.record, Why::Range))
        );
        assert_eq!(
            change_word(&rom, span.start + 2, 0).err(),
            Some(Refused::new(case.record, Why::Unknown))
        );
        assert_eq!(
            change_word(&rom, span.end - 4, 0xffff).err(),
            Some(Refused::new(case.record, Why::Layout))
        );
        assert_eq!(
            change_word(&rom, span.end - 2, span.end - 4).err(),
            Some(Refused::new(case.record, Why::Layout))
        );
    }
    for start in [BRAIN.span.start, RETURN.span.start] {
        assert_eq!(
            change_word(&rom, start, 1).err(),
            Some(Refused::new("flashback returning brain", Why::Layout))
        );
    }
    assert_eq!(
        change_word(&rom, RING.span.end - 2, RING.span.start).err(),
        Some(Refused::new(RING_CASE.record, Why::Layout))
    );
    check_scene_motion(&scene);
}
