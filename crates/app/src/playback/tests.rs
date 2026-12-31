use super::*;

#[test]
fn finishing_work_and_reading_input_are_independent() {
    assert_eq!(
        timing("finished hold"),
        Some(Timing {
            work: CutEnd::Finished,
            poll: Poll::Hold
        })
    );
    assert_eq!(
        timing("unfinished poll"),
        Some(Timing {
            work: CutEnd::Unfinished,
            poll: Poll::Read
        })
    );
    for invalid in [
        "",
        "finished",
        "maybe poll",
        "finished wait",
        "finished poll extra",
    ] {
        assert_eq!(timing(invalid), None);
    }
}

#[test]
fn movie_frames_have_one_four_digit_word_each() {
    assert_eq!(movie_word("00a0"), Some(160));
    for invalid in ["", "+000", "00000", "000", "000g", "0000 0000"] {
        assert_eq!(movie_word(invalid), None);
    }
}
