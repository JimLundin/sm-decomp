use super::{CAPTION_DIMMING, Definition, validate};
use render::colour_effects::{ColourEffectRef, Place, RunningEffect};
use types::program::{At, Cursor, Frames, StepIndex, clip};

#[test]
fn recorded_progress_has_an_exact_start_and_whole_shows() {
    let definition = Definition {
        id: 1,
        list: 10,
        first_sample: 14,
        sample_size: 6,
        samples: 2,
        hold: 3,
    };
    for (address, hold, shown) in [
        (10, 1, clip::START.at),
        (20, 3, At::On(StepIndex(0))),
        (26, 1, At::On(StepIndex(1))),
    ] {
        assert_eq!(
            definition
                .shown(address, Frames::new(hold).unwrap())
                .unwrap(),
            shown
        );
    }
    for (address, hold) in [(10, 2), (12, 1), (14, 1), (19, 1), (20, 4), (32, 1)] {
        let source = match hold {
            4 => "recorded colour effect timer",
            _ => "recorded colour effect pointer",
        };
        assert_eq!(
            definition.shown(address, Frames::new(hold).unwrap()).err(),
            Some(super::Outcome::DataFailure {
                cut: None,
                source: source.into(),
            })
        );
    }
}

#[test]
fn a_recorded_last_show_and_its_remaining_hold_seed_the_matching_cursor() {
    let hold = Frames::of::<2>();
    let last = CAPTION_DIMMING.first_sample.strict_add(
        CAPTION_DIMMING
            .samples
            .strict_mul(CAPTION_DIMMING.sample_size),
    );
    let place = Place::Running(RunningEffect {
        effect: ColourEffectRef(3),
        cursor: Cursor {
            at: CAPTION_DIMMING.shown(last, hold).unwrap(),
            hold,
            counter: None,
        },
    });
    assert_eq!(
        place,
        Place::Running(RunningEffect {
            effect: ColourEffectRef(3),
            cursor: Cursor {
                at: At::On(StepIndex(7)),
                hold: Frames::of::<2>(),
                counter: None
            },
        })
    );
    validate(&place).unwrap();
}

#[test]
fn a_running_light_cannot_use_the_free_place_identifier() {
    validate(&Place::Free).unwrap();
    let running = Place::Running(RunningEffect {
        effect: ColourEffectRef(0),
        cursor: clip::START,
    });
    assert_eq!(
        validate(&running).err(),
        Some(super::Outcome::DataFailure {
            cut: None,
            source: "played colour effect identifier".into(),
        })
    );
}

#[test]
fn a_bad_played_cursor_cannot_alias_the_first_or_last_show() {
    for at in [
        At::Before(StepIndex(1)),
        At::On(StepIndex(65535)),
        At::On(StepIndex(usize::MAX)),
    ] {
        let place = Place::Running(RunningEffect {
            effect: ColourEffectRef(1),
            cursor: Cursor { at, ..clip::START },
        });
        assert_eq!(
            validate(&place).err(),
            Some(super::Outcome::DataFailure {
                cut: None,
                source: "played colour effect cursor".into(),
            })
        );
    }
}
