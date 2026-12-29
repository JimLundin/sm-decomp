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
            .map(|&bits| Colour::new(bits).unwrap())
            .collect(),
        Frames::new(hold).unwrap(),
    )
}

fn repeated_shows(count: usize) -> Vec<Step<Clip<Vec<Colour>>>> {
    std::iter::repeat_n(show(1, &[1]), count)
        .chain([Step::End])
        .collect()
}

struct ColourAdmissionCase {
    id: String,
    width: u8,
    steps: Vec<Step<Clip<Vec<Colour>>>>,
    expected: Result<(), BrokenContent>,
}

fn colour_admission_cases() -> Vec<ColourAdmissionCase> {
    Vec::from_iter(
        ending_cases()
            .into_iter()
            .chain(row_cases())
            .chain(sample_cases()),
    )
}

fn ending_cases() -> [ColourAdmissionCase; 4] {
    use BrokenContent::InvalidEnding;

    [
        ColourAdmissionCase {
            id: "C-program-ends".to_owned(),
            width: 254,
            steps: Vec::from([show(1, &[1, 2]), Step::End]),
            expected: Ok(()),
        },
        ColourAdmissionCase {
            id: "C-program-loops".to_owned(),
            width: 255,
            steps: Vec::from([show(65_535, &[1]), Step::Goto(StepIndex(0))]),
            expected: Ok(()),
        },
        ColourAdmissionCase {
            id: "C-program-missing-end".to_owned(),
            width: 0,
            steps: Vec::from([show(1, &[1])]),
            expected: Err(InvalidEnding),
        },
        ColourAdmissionCase {
            id: "C-program-late-loop".to_owned(),
            width: 0,
            steps: Vec::from([show(1, &[1]), show(2, &[2]), Step::Goto(StepIndex(1))]),
            expected: Err(InvalidEnding),
        },
    ]
}

fn row_cases() -> [ColourAdmissionCase; 4] {
    use BrokenContent::{NoColours, NonShowRow, PastLastColour};

    [
        ColourAdmissionCase {
            id: "C-program-interleaves-ends".to_owned(),
            width: 0,
            steps: Vec::from([show(1, &[1]), Step::End, show(1, &[2]), Step::End]),
            expected: Err(NonShowRow),
        },
        ColourAdmissionCase {
            id: "C-program-empty-show".to_owned(),
            width: 0,
            steps: Vec::from([show(1, &[]), Step::End]),
            expected: Err(NoColours),
        },
        ColourAdmissionCase {
            id: "C-program-past-palette".to_owned(),
            width: 255,
            steps: Vec::from([show(1, &[1, 2]), Step::End]),
            expected: Err(PastLastColour),
        },
        ColourAdmissionCase {
            id: "C-program-maximum-shows".to_owned(),
            width: 0,
            steps: repeated_shows(65_535),
            expected: Ok(()),
        },
    ]
}

fn sample_cases() -> [ColourAdmissionCase; 3] {
    use BrokenContent::{NoSamples, NonShowRow, TooManySamples};

    [
        ColourAdmissionCase {
            id: "C-program-too-many-shows".to_owned(),
            width: 0,
            steps: repeated_shows(65_536),
            expected: Err(TooManySamples),
        },
        ColourAdmissionCase {
            id: "C-program-no-shows".to_owned(),
            width: 0,
            steps: Vec::from([Step::End]),
            expected: Err(NoSamples),
        },
        ColourAdmissionCase {
            id: "a clip cannot repeat with a count".to_owned(),
            width: 0,
            steps: Vec::from([
                show(1, &[1]),
                Step::Repeat {
                    from: StepIndex(0),
                    times: Times::new(2).unwrap(),
                },
                Step::End,
            ]),
            expected: Err(NonShowRow),
        },
    ]
}

#[test]
fn program_admission_cases_at_construction_and_load() {
    let cases = colour_admission_cases();
    for ColourAdmissionCase {
        id,
        width: first_colour,
        steps,
        expected: want,
    } in cases
    {
        let program = Program(steps);
        let built = ColourEffect::new(first_colour, program.clone());
        assert_eq!(
            built.as_ref().map(|_| ()).map_err(|&error| error),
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
                assert_eq!(loaded.ok(), None, "{id}");
            }
        }
    }
}
