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

const A: u16 = 0x0080;
const B: u16 = 0x8000;
const START: u16 = 0x1000;

#[test]
fn every_button_needs_its_own_control() {
    use BindingFault::{DuplicateButton, DuplicateControl, InvalidButton, MissingButton};
    assert_eq!(Bindings::new([("left", A)]).err(), Some(MissingButton));
    assert_eq!(
        Bindings::new([("left", A), ("left", B)]).err(),
        Some(DuplicateControl)
    );
    assert_eq!(
        Bindings::new([("left", A), ("right", A)]).err(),
        Some(DuplicateButton)
    );
    for invalid in [0, 1, A | B] {
        assert_eq!(
            Bindings::new([("left", invalid)]).err(),
            Some(InvalidButton)
        );
    }
}

#[test]
fn default_controls_match_each_pad_button_and_refuse_unknown_controls() {
    let bindings = Bindings::default();
    for (_, bit) in pad::bits() {
        assert_eq!(bindings.word([bit]), Ok(bit));
    }
    assert_eq!(bindings.word([]), Ok(0));
    assert_eq!(bindings.word([START, 1]), Err(Stop::InvalidController));
}

#[test]
fn a_request_reads_one_snapshot_of_all_mapped_controls() {
    let bindings = Bindings::new(pad::bits().map(|(_, bit)| {
        let control = match bit {
            A => B,
            B => A,
            _ => bit,
        };
        (control, bit)
    }))
    .unwrap();
    let mut reads = Vec::new();
    {
        let mut sample = bindings.sampler(|cut| {
            reads.push(cut);
            match cut {
                2 => Ok([START, A]),
                4 => Ok([START, B]),
                _ => Err(Stop::EndOfInput),
            }
        });
        assert_eq!(sample(2), Ok(START | B));
        assert_eq!(sample(4), Ok(START | A));
        assert_eq!(sample(5), Err(Stop::EndOfInput));
    }
    assert_eq!(reads, [2, 4, 5]);
}
