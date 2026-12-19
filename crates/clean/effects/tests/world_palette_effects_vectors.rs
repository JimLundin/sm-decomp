#![cfg(test)]

use core::num;
use std::collections::BTreeMap;

use effects::palette::{Cut, Request, Rules, Unsupported, check_state, play_cut};
use render::colour_effects::{
    ColourEffect, ColourEffectRef, ColourEffectsState, ColourReplacementRefusal, EffectContent,
    Place, RunningEffect,
};
use render::{Colour, PALETTE_SLOTS, Palette};
use serde::Deserialize;
use types::program::{At, Cursor, Frames, Program, Step, StepIndex, Times, clip};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    effects: BTreeMap<String, EffectRow>,
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectRow {
    first: u8,
    end: EndingRow,
    samples: Vec<SampleRow>,
}

#[derive(Clone, Copy, Deserialize)]
enum EndingRow {
    Ends,
    StartsOver,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleRow {
    frames: Frames,
    colours: Vec<Colour>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(from = "bool")]
enum Admission {
    #[default]
    Supported,
    Unsupported,
}

types::stored_choice!(Admission, false => Supported, true => Unsupported);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(default)]
    requests: Vec<RequestRow>,
    #[serde(default = "one_frame")]
    frames: u8,
    rules: Option<RulesRow>,
    #[serde(default)]
    unsupported: Admission,
    before: Snapshot,
    after: Option<Snapshot>,
}

const fn one_frame() -> u8 {
    1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    places: num::NonZeroU8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RequestRow {
    start: Option<String>,
    stop: Option<bool>,
    replace: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    places: Vec<PlaceRow>,
    palette: BTreeMap<String, Colour>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceRow {
    effect: Option<String>,
    shown: Option<u16>,
    left: Option<u16>,
}

struct Effects {
    content: EffectContent,
    names: BTreeMap<String, ColourEffectRef>,
}

const MISSING: ColourEffectRef = ColourEffectRef(u16::MAX);

impl Effects {
    fn new(rows: &BTreeMap<String, EffectRow>) -> Self {
        let mut content = EffectContent::new();
        let mut names = BTreeMap::new();
        for (index, (name, row)) in rows.iter().enumerate() {
            let reference = ColourEffectRef(u16::try_from(index).unwrap());
            let shows = row
                .samples
                .iter()
                .map(|sample| clip::show(sample.colours.clone(), sample.frames));
            let ending = match row.end {
                EndingRow::Ends => Step::End,
                EndingRow::StartsOver => Step::Goto(StepIndex(0)),
            };
            let program = Program(shows.chain([ending]).collect());
            let effect = ColourEffect::new(row.first, program).unwrap();
            content.insert(reference, effect);
            names.insert(name.clone(), reference);
        }
        Self { content, names }
    }

    fn reference(&self, name: &str) -> ColourEffectRef {
        match (name, self.names.get(name)) {
            ("Missing", _) => MISSING,
            (_, Some(reference)) => *reference,
            (_, None) => panic!("no effect {name}"),
        }
    }

    fn place(&self, row: &PlaceRow) -> Place {
        match (&row.effect, row.shown, row.left) {
            (None, None, None) => Place::Free,
            (Some(name), Some(samples_shown), Some(frames_left)) => Place::Running(RunningEffect {
                effect: self.reference(name),
                cursor: observed_cursor(samples_shown, frames_left),
            }),
            _ => panic!("a place is {{}} or has effect, shown and left"),
        }
    }

    fn state(&self, snapshot: &Snapshot, rules: Rules) -> ColourEffectsState {
        let mut places: Vec<Place> = snapshot.places.iter().map(|row| self.place(row)).collect();
        let count = usize::from(rules.places.get());
        if places.len() < count {
            places.resize(count, Place::Free);
        }
        ColourEffectsState { places }
    }

    fn request(&self, row: &RequestRow) -> Request {
        match (&row.start, row.stop, &row.replace) {
            (Some(name), None, None) => Request::Start(self.reference(name)),
            (None, Some(true), None) => Request::StopAll,
            (None, None, Some(name)) => Request::ReplaceActive(self.reference(name)),
            _ => panic!("a request sets one of start, stop or replace"),
        }
    }
}

fn observed_cursor(shown: u16, left: u16) -> Cursor {
    Cursor {
        at: match shown {
            0 => At::Before(StepIndex(0)),
            _ => At::On(StepIndex(usize::from(shown.saturating_sub(1)))),
        },
        hold: Frames::new(left.checked_add(1).unwrap()).unwrap(),
        counter: None,
    }
}

fn colours(listed: &BTreeMap<String, Colour>, mut palette: Palette) -> Palette {
    for (number, colour) in listed {
        let number: usize = number.parse().unwrap();
        palette.0[number] = *colour;
    }
    palette
}

fn read_file() -> VectorFile {
    let text = vector_file::read("world-palette-effects").unwrap();
    toml::from_str(&text).unwrap()
}

fn run(effects: &Effects, vector: &Vector) -> Result<(), String> {
    let mut rules = Rules::REFERENCE;
    if let Some(row) = &vector.rules {
        rules.places = row.places;
    }
    let requests: Vec<Request> = vector
        .requests
        .iter()
        .map(|row| effects.request(row))
        .collect();
    let before_state = effects.state(&vector.before, rules);
    let before_palette = colours(
        &vector.before.palette,
        Palette([Colour::BLACK; PALETTE_SLOTS]),
    );
    let mut state = before_state.clone();
    let mut palette = before_palette.clone();
    let result = play_cut(
        &mut state,
        &mut palette,
        Cut {
            content: &effects.content,
            rules,
            requests: &requests,
            finished_frames: vector.frames,
        },
    );
    let (want_state, want_palette, want_refused) =
        match (&vector.after, bool::from(vector.unsupported)) {
            (Some(after), false) => (
                effects.state(after, rules),
                colours(&after.palette, before_palette),
                false,
            ),
            (None, true) => (before_state.clone(), before_palette, true),
            _ => return Err("a vector has an after or is unsupported, not both".into()),
        };
    if result.is_err() != want_refused {
        return Err(format!("refused: want {want_refused}, got {result:?}"));
    }
    if !want_refused && let Err(why) = check_state(&before_state, &effects.content, rules) {
        return Err(format!("before: a valid State refused, {why:?}"));
    }
    if state != want_state {
        return Err(format!(
            "places: want {:?}, got {:?}",
            want_state.places, state.places
        ));
    }
    let wrong: Vec<String> = (0..PALETTE_SLOTS)
        .filter(|&number| palette.0[number] != want_palette.0[number])
        .map(|number| {
            format!(
                "colour {number}: want {:#06X}, got {:#06X}",
                want_palette.0[number].bits(),
                palette.0[number].bits()
            )
        })
        .collect();
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    }
}

#[test]
fn every_vector_passes() {
    let file = read_file();
    let effects = Effects::new(&file.effects);
    assert!(!effects.names.contains_key("Missing"));
    let failures: Vec<String> = file
        .vector
        .iter()
        .filter_map(|vector| {
            run(&effects, vector)
                .err()
                .map(|why| format!("{}: {why}", vector.id))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(!file.vector.is_empty());
}

const fn on(step: usize, hold: Frames) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold,
        counter: None,
    }
}

#[test]
fn refused_cursor_leaves_the_whole_cut_as_supplied() {
    let effects = Effects::new(&read_file().effects);
    let effect = effects.reference("Long");
    let rules = Rules::REFERENCE;
    let supplied_palette = Palette([Colour::new(13).unwrap(); PALETTE_SLOTS]);
    let cases: [(_, _, &[Request]); 4] = [
        (
            "C-restore-before-later",
            Cursor {
                at: At::Before(StepIndex(1)),
                ..clip::START
            },
            &[Request::StopAll],
        ),
        (
            "C-restore-before-longer",
            Cursor {
                hold: Frames::of::<2>(),
                ..clip::START
            },
            &[],
        ),
        ("C-restore-on-terminal", on(2, Frames::ONE), &[]),
        (
            "C-restore-with-repeat",
            Cursor {
                counter: Times::new(2),
                ..on(0, Frames::ONE)
            },
            &[],
        ),
    ];
    for (id, cursor, requests) in cases {
        let mut state = ColourEffectsState::all_free(rules.places);
        state.places[0] = Place::Running(RunningEffect { effect, cursor });
        let before = state.clone();
        let mut palette = supplied_palette.clone();
        assert!(!effects.content[&effect].admits(cursor), "{id}");
        let result = play_cut(
            &mut state,
            &mut palette,
            Cut {
                content: &effects.content,
                rules,
                requests,
                finished_frames: 1,
            },
        );
        assert_eq!(result, Err(Unsupported::InvalidPlace(1)), "{id}");
        assert_eq!(state, before, "{id}");
        assert_eq!(palette, supplied_palette, "{id}");
    }
}

#[test]
fn restored_places_continue_with_their_stored_cursors() {
    let effects = Effects::new(&read_file().effects);
    let long = effects.reference("Long");
    let beacon = effects.reference("Beacon");
    let cut = Cut {
        content: &effects.content,
        rules: Rules::REFERENCE,
        requests: &[],
        finished_frames: 0,
    };
    let mut state = ColourEffectsState::all_free(cut.rules.places);
    let supplied = Colour::new(5).unwrap();
    let mut palette = Palette([supplied; PALETTE_SLOTS]);
    play_cut(
        &mut state,
        &mut palette,
        Cut {
            requests: &[Request::Start(long)],
            finished_frames: 3,
            ..cut
        },
    )
    .unwrap();
    play_cut(
        &mut state,
        &mut palette,
        Cut {
            requests: &[Request::Start(beacon)],
            ..cut
        },
    )
    .unwrap();
    palette.0[10] = supplied;

    let text = toml::to_string(&state).unwrap();
    let mut restored: ColourEffectsState = toml::from_str(&text).unwrap();
    let mut restored_palette = palette.clone();
    assert_eq!(restored, state);
    check_state(&restored, cut.content, cut.rules).unwrap();
    assert_eq!(
        restored.places[0],
        Place::Running(RunningEffect {
            effect: long,
            cursor: on(0, Frames::of::<3>()),
        })
    );
    assert_eq!(
        restored.places[1],
        Place::Running(RunningEffect {
            effect: beacon,
            cursor: clip::START,
        })
    );
    for finished_frames in [0, 1, 2, 1, 1, 1] {
        let next = Cut {
            finished_frames,
            ..cut
        };
        play_cut(&mut state, &mut palette, next).unwrap();
        play_cut(&mut restored, &mut restored_palette, next).unwrap();
        assert_eq!(restored, state);
        assert_eq!(restored_palette, palette);
        if finished_frames == 0 {
            assert_eq!(restored_palette.0[10], supplied);
        }
    }
    assert_eq!(restored.places[0], Place::Free);
    assert_eq!(restored_palette.0[10], Colour::new(0x2222).unwrap());
}

#[test]
fn replacing_a_look_preserves_widths_timing_order_and_destinations() {
    let effects = Effects::new(&read_file().effects);
    let narrowing = effects.reference("Narrowing");
    let wide = effects.reference("Wide");
    let mut changed_content = effects.content.clone();
    let changed = changed_content.get_mut(&narrowing).unwrap();
    let replacement = [11, 12, 13].map(|bits| Colour::new(bits).unwrap());
    assert_eq!(
        changed.replace_colours(StepIndex(0), &replacement[..1]),
        Err(ColourReplacementRefusal::WrongWidth),
    );
    assert_eq!(
        changed.replace_colours(StepIndex(2), &replacement),
        Err(ColourReplacementRefusal::MissingShow),
    );
    assert_eq!(changed, &effects.content[&narrowing]);
    changed.replace_colours(StepIndex(0), &replacement).unwrap();

    let original_cut = Cut {
        content: &effects.content,
        rules: Rules::REFERENCE,
        requests: &[Request::Start(wide), Request::Start(narrowing)],
        finished_frames: 0,
    };
    let changed_cut = Cut {
        content: &changed_content,
        ..original_cut
    };
    let mut original_state = ColourEffectsState::all_free(original_cut.rules.places);
    let mut changed_state = original_state.clone();
    let before = Palette([Colour::new(7).unwrap(); PALETTE_SLOTS]);
    let mut original_palette = before.clone();
    let mut changed_palette = before.clone();
    play_cut(&mut original_state, &mut original_palette, original_cut).unwrap();
    play_cut(&mut changed_state, &mut changed_palette, changed_cut).unwrap();
    assert_eq!(original_state, changed_state);
    assert_eq!(original_palette, before);
    assert_eq!(changed_palette, before);

    let cases = [
        ([1, 2, 3, 4, 5, 6], [1, 2, 3, 11, 12, 13]),
        ([1, 2, 3, 9, 5, 6], [1, 2, 3, 9, 12, 13]),
        ([1, 2, 3, 9, 5, 6], [1, 2, 3, 9, 12, 13]),
        ([1, 2, 3, 9, 5, 6], [1, 2, 3, 9, 12, 13]),
    ];
    for (original, changed) in cases {
        play_cut(
            &mut original_state,
            &mut original_palette,
            Cut {
                requests: &[],
                finished_frames: 1,
                ..original_cut
            },
        )
        .unwrap();
        play_cut(
            &mut changed_state,
            &mut changed_palette,
            Cut {
                requests: &[],
                finished_frames: 1,
                ..changed_cut
            },
        )
        .unwrap();
        assert_eq!(original_state, changed_state);
        let expected = |bits: [u16; 6]| {
            let mut palette = before.clone();
            palette.0[250..].copy_from_slice(&bits.map(|value| Colour::new(value).unwrap()));
            palette
        };
        assert_eq!(original_palette, expected(original));
        assert_eq!(changed_palette, expected(changed));
    }
    assert_eq!(
        original_state,
        ColourEffectsState::all_free(original_cut.rules.places)
    );
}
