use super::{
    BRAIN, ClipImage, LARGE, Lorom, PROGRAM_BANK, RETURN, RING, Refused, RingLook, RingMotion,
    RomAddress, SMALL, Scene, Step, StepIndex, Why, load,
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
const CLIP_CASES: &[ClipCase] = &[
    ClipCase {
        span: BRAIN.span,
        record: "flashback brain",
    },
    ClipCase {
        span: RETURN.span,
        record: "flashback returning brain",
    },
    ClipCase {
        span: RING.span,
        record: "flashback ring",
    },
    ClipCase {
        span: SMALL.span,
        record: "flashback small burst",
    },
    ClipCase {
        span: LARGE.span,
        record: "flashback large burst",
    },
];

#[derive(Debug, PartialEq, Eq)]
enum BurstStep {
    Shown,
    Hidden,
    Restart,
    Other,
}

type BurstFrame = Step<types::program::clip::Clip<Option<ClipImage>>>;

fn burst_ends(steps: &[BurstFrame]) -> Option<[&BurstFrame; 3]> {
    match steps {
        [first, .., hidden, restart] => Some([first, hidden, restart]),
        _ => None,
    }
}

const fn burst_step(step: &BurstFrame) -> BurstStep {
    match step {
        Step::Show { shows: Some(_), .. } => BurstStep::Shown,
        Step::Show { shows: None, .. } => BurstStep::Hidden,
        Step::Goto(StepIndex(0)) => BurstStep::Restart,
        Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::Family(_)
        | Step::End => BurstStep::Other,
    }
}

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
        assert_eq!(
            burst_ends(burst.steps()).map(|ends| ends.map(burst_step)),
            Some([BurstStep::Shown, BurstStep::Hidden, BurstStep::Restart])
        );
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn each_picture_list_checks_its_own_shows_and_back_edge() {
    let rom = crate::rom::test_image();
    let scene = load(Lorom::new(&rom)).unwrap();
    for case in CLIP_CASES {
        let span = &case.span;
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
        Some(Refused::new("flashback ring", Why::Layout))
    );
    check_scene_motion(&scene);
}
