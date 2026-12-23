use scenes::clip;
use types::program::clip::show;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex};

#[test]
fn a_representable_age_can_restore_a_show_ending_beyond_the_age_limit() {
    let clip = Program(Vec::from([
        show(1_u8, Frames::of::<65_535>()),
        show(2, Frames::of::<2>()),
        Step::End,
    ]));
    let second = Cursor {
        at: At::On(StepIndex(1)),
        hold: Frames::of::<2>(),
        counter: None,
    };
    assert_eq!(clip::age(second, &clip), Some(u16::MAX));
    assert_eq!(clip::at_age(&clip, u16::MAX), Some(second));
    assert_eq!(clip::age(clip::advanced(second, &clip), &clip), None);
}

#[test]
fn age_is_defined_only_for_the_pictures_before_the_first_control_row() {
    let clip = Program(Vec::from([
        show(1_u8, Frames::of::<2>()),
        show(2, Frames::ONE),
        Step::Goto(StepIndex(0)),
    ]));
    let mut cursor = clip::begun(&clip).unwrap();
    for age in 0..3 {
        assert_eq!(clip::at_age(&clip, age), Some(cursor));
        assert_eq!(clip::age(cursor, &clip), Some(age));
        cursor = clip::advanced(cursor, &clip);
    }
    assert_eq!(clip::at_age(&clip, 3), None);
}
