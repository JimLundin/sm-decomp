use super::{EffectShape, Ending, PALETTES, effect};
use crate::reader::{Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::zebes::{Colour, ColourEffect};
use types::program::{Frames, Program, Step, StepIndex, clip};

fn read(words: &[u16], ending: Ending) -> Result<ColourEffect, Refused> {
    let bytes: Vec<u8> = std::iter::repeat_n(0, usize::from(PALETTES & 0x7f) * 0x8000)
        .chain(
            [0u16, 0x8004, 0xc655, 10]
                .into_iter()
                .flat_map(u16::to_le_bytes),
        )
        .chain(words.iter().copied().flat_map(u16::to_le_bytes))
        .collect();
    let reader = Reader::new(Lorom::new(&bytes), "test palette clip");
    effect(
        reader,
        0x8000,
        EffectShape {
            rows: 1,
            colours_per_row: 1,
        },
        ending,
    )
}

#[test]
fn a_palette_list_imports_one_show_and_the_checked_ending() {
    let ending = read(&[0x7fff, 0, 0xc595, 0xc5cf], Ending::Ends).unwrap();
    assert_eq!(ending.first_colour(), 5);
    assert_eq!(
        ending.program(),
        &Program(vec![
            clip::show(vec![Colour::BLACK], Frames::of::<32767>()),
            Step::End
        ])
    );
    let repeating = read(
        &[0xc61e, 0x800c, 1, 0, 0xc595, 0xc61e, 0x800c],
        Ending::StartsOver,
    )
    .unwrap();
    assert_eq!(
        repeating.program(),
        &Program(vec![
            clip::show(vec![Colour::BLACK], Frames::ONE),
            Step::Goto(StepIndex(0))
        ])
    );
}

#[test]
fn palette_hold_words_stop_before_the_instructions() {
    for duration in [0, 0x8000, 0xffff] {
        assert_eq!(
            read(&[duration, 0, 0xc595, 0xc5cf], Ending::Ends),
            Err(Refused::new("test palette clip", Why::Range))
        );
    }
}

#[test]
fn the_ending_cannot_change_or_loop_into_a_show() {
    for (rows, ending) in [
        ([1, 0, 0xc595, 0xc61e, 0x800a], Ending::StartsOver),
        ([1, 0, 0xc595, 0xc5cf, 0], Ending::StartsOver),
        ([1, 0, 0xc595, 0xc61e, 0x8008], Ending::Ends),
        ([1, 0, 0xc5cf, 0xc5cf, 0], Ending::Ends),
    ] {
        assert_eq!(
            read(&rows, ending),
            Err(Refused::new("test palette clip", Why::Layout))
        );
    }
}
