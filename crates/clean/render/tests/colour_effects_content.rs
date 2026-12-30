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

#[test]
fn owner_samples_must_fit_a_visible_band_before_playback() {
    use render::colour_effects::Ending;
    use render::{ActorOwner, ColourBand};
    let band = |first, width| ColourBand::within_set(ActorOwner(0), first, width);
    for (first, width) in [(0, 1), (1, 0), (10, 7), (usize::MAX, 2), (2, usize::MAX)] {
        assert_eq!(band(first, width), None);
    }
    let target = band(9, 6).unwrap();
    let too_wide = Vec::from([Colour::BLACK; 7]);
    assert_eq!(
        ColourEffect::samples(
            target,
            [Vec::from([Colour::BLACK]), too_wide],
            Ending::Repeat
        ),
        Err(BrokenContent::PastLastColour)
    );
}

#[test]
fn the_same_sample_follows_its_tile_owner_and_leaves_every_other_colour_alone() {
    use render::colour_effects::Ending;
    use render::{
        ActorOwner, ActorSet, ColourBand, OwnerSets, Palette, Palettes, SpriteSet, TileSet,
    };
    let owner = ActorOwner(0);
    let target = ColourBand::within_set(owner, 9, 6).unwrap();
    let shades = [1, 2, 3, 4, 5, 6].map(|bits| Colour::new(bits).unwrap());
    let effect = ColourEffect::samples(target, [shades.to_vec()], Ending::Repeat).unwrap();
    let sample = effect.sample(StepIndex(0)).unwrap();
    let sets = |assignment| OwnerSets {
        actors_by_number: Vec::from([assignment]),
        beam: SpriteSet::of::<0>(),
        suit: SpriteSet::of::<1>(),
        flashing: SpriteSet::of::<2>(),
        common: SpriteSet::of::<3>(),
    };
    for (row, first) in [(2, 41), (4, 73)] {
        let mut palette = Palettes::BLACK;
        let assigned = sets(Some(ActorSet::Tile(TileSet::new(row).unwrap())));
        sample.lay(&assigned, &mut palette.current).unwrap();
        let mut expected = Palette::BLACK;
        expected.lay_from(first, &shades);
        assert_eq!(palette.current, expected);
        assert_eq!(palette.target, Palette::BLACK);
    }
    let mut untouched = Palette::BLACK;
    assert_eq!(
        sample.lay(&sets(None), &mut untouched),
        Err(render::NoOwnerSet(render::ColourOwner::Actor(owner)))
    );
    assert_eq!(untouched, Palette::BLACK);
}

#[test]
fn eligible_turns_and_elapsed_time_agree_at_the_end_and_on_wrap() {
    use render::colour_effects::Ending;
    let band = render::ColourBand::visible(render::ColourOwner::Common);
    let effect = |ending| {
        let rows = [1, 2].map(|bits| Vec::from([Colour::new(bits).unwrap()]));
        ColourEffect::samples(band, rows, ending).unwrap()
    };
    let once = effect(Ending::Stop);
    let cycle = effect(Ending::Repeat);
    for program in [&once, &cycle] {
        for shown in 0..=2 {
            assert_eq!(
                program.after(shown).map(|sample| sample.step),
                program.at_elapsed(shown)
            );
        }
    }
    assert_eq!(once.after(2), None);
    assert_eq!(cycle.after(2), cycle.sample(StepIndex(0)));
    assert_eq!(cycle.at_elapsed(u16::MAX), Some(StepIndex(1)));
    assert_eq!(once.at_elapsed(u16::MAX), None);
}
