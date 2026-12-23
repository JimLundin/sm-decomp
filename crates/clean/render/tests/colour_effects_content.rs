#![cfg(test)]

use serde::Serialize;
use types::program::clip::{self, Clip};
use types::program::{Frames, Program, Step, StepIndex, Times};

use render::Colour;
use render::colour_effects::{BrokenContent, ColourEffect};

#[derive(Serialize)]
struct Candidate {
    first_colour: u8,
    program: Program<Clip<Vec<Colour>>>,
}

fn show(hold: u16, colours: &[u16]) -> Step<Clip<Vec<Colour>>> {
    clip::show(
        colours
            .iter()
            .map(|bits| Colour::new(*bits).unwrap())
            .collect(),
        Frames::new(hold).unwrap(),
    )
}

fn repeated_shows(count: usize) -> Vec<Step<Clip<Vec<Colour>>>> {
    std::iter::repeat_n(show(1, &[1]), count)
        .chain([Step::End])
        .collect()
}

#[test]
fn program_admission_cases_at_construction_and_load() {
    use BrokenContent::{
        InvalidEnding, NoColours, NoSamples, NonShowRow, PastTheLastColour, TooManySamples,
    };

    let cases = [
        (
            "C-program-ends",
            254,
            vec![show(1, &[1, 2]), Step::End],
            Ok(()),
        ),
        (
            "C-program-loops",
            255,
            vec![show(65_535, &[1]), Step::Goto(StepIndex(0))],
            Ok(()),
        ),
        (
            "C-program-missing-end",
            0,
            vec![show(1, &[1])],
            Err(InvalidEnding),
        ),
        (
            "C-program-late-loop",
            0,
            vec![show(1, &[1]), show(2, &[2]), Step::Goto(StepIndex(1))],
            Err(InvalidEnding),
        ),
        (
            "C-program-interleaves-ends",
            0,
            vec![show(1, &[1]), Step::End, show(1, &[2]), Step::End],
            Err(NonShowRow),
        ),
        (
            "C-program-empty-show",
            0,
            vec![show(1, &[]), Step::End],
            Err(NoColours),
        ),
        (
            "C-program-past-palette",
            255,
            vec![show(1, &[1, 2]), Step::End],
            Err(PastTheLastColour),
        ),
        ("C-program-maximum-shows", 0, repeated_shows(65_535), Ok(())),
        (
            "C-program-too-many-shows",
            0,
            repeated_shows(65_536),
            Err(TooManySamples),
        ),
        (
            "C-program-no-shows",
            0,
            Vec::from([Step::End]),
            Err(NoSamples),
        ),
        (
            "a clip cannot repeat with a count",
            0,
            vec![
                show(1, &[1]),
                Step::Repeat {
                    from: StepIndex(0),
                    times: Times::new(2).unwrap(),
                },
                Step::End,
            ],
            Err(NonShowRow),
        ),
    ];
    for (id, first_colour, steps, want) in cases {
        let program = Program(steps);
        let built = ColourEffect::new(first_colour, program.clone());
        assert_eq!(
            built.as_ref().map(|_| ()).map_err(|error| *error),
            want,
            "{id}"
        );
        let text = toml::to_string(&Candidate {
            first_colour,
            program,
        })
        .unwrap();
        let loaded = toml::from_str::<ColourEffect>(&text);
        match built {
            Ok(effect) => {
                assert_eq!(toml::to_string(&effect).unwrap(), text, "{id}");
                assert_eq!(loaded.unwrap(), effect, "{id}");
            }
            Err(_) => {
                assert!(loaded.is_err(), "{id}");
            }
        }
    }
}
