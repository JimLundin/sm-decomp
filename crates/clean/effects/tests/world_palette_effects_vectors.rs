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
    vector: vector_file::NonEmpty<Vector>,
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

#[derive(Deserialize)]
#[serde(tag = "outcome", deny_unknown_fields)]
enum Expected {
    Applied { state: Snapshot },
    Unsupported(vector_file::EmptyTable),
}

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
    before: Snapshot,
    expected: Expected,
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
#[serde(tag = "kind", deny_unknown_fields)]
enum RequestRow {
    Start { effect: String },
    StopAll(vector_file::EmptyTable),
    ReplaceActive { effect: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    places: Vec<PlaceRow>,
    palette: vector_file::Indexed<Colour>,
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

fn reference_at(index: usize) -> ColourEffectRef {
    ColourEffectRef(u16::try_from(index).unwrap())
}

const MISSING: ColourEffectRef = ColourEffectRef(u16::MAX);

impl Effects {
    fn new(rows: &BTreeMap<String, EffectRow>) -> Self {
        let mut content = EffectContent::new();
        let names = rows
            .keys()
            .enumerate()
            .map(|(index, name)| (name.clone(), reference_at(index)))
            .collect();
        for (index, row) in rows.values().enumerate() {
            let reference = reference_at(index);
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
            let _ = content.insert(reference, effect);
        }
        Self { content, names }
    }

    fn reference(&self, name: &str) -> ColourEffectRef {
        match (name, self.names.get(name)) {
            ("Missing", _) => MISSING,
            (_, Some(&reference)) => reference,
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
        let count = usize::from(rules.places.get());
        let free = core::iter::repeat_n(Place::Free, count.saturating_sub(snapshot.places.len()));
        ColourEffectsState {
            places: snapshot
                .places
                .iter()
                .map(|row| self.place(row))
                .chain(free)
                .collect(),
        }
    }

    fn request(&self, row: &RequestRow) -> Request {
        match row {
            RequestRow::Start { effect } => Request::Start(self.reference(effect)),
            RequestRow::StopAll(_) => Request::StopAll,
            RequestRow::ReplaceActive { effect } => Request::ReplaceActive(self.reference(effect)),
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

fn colours(
    vector_file::Indexed(listed): &vector_file::Indexed<Colour>,
    Palette(mut slots): Palette,
) -> Palette {
    for (&number, &colour) in listed {
        slots[usize::from(number)] = colour;
    }
    Palette(slots)
}

fn read_file() -> VectorFile {
    vector_file::load("world-palette-effects").expect("the vector file reads")
}

struct CutOutput {
    state: ColourEffectsState,
    palette: Palette,
}

fn wrong_colour(number: usize, actual: Colour, expected: Colour) -> String {
    format!(
        "colour {number}: want {:#06X}, got {:#06X}",
        expected.bits(),
        actual.bits()
    )
}

fn named_run(effects: &Effects, vector: &Vector) -> Result<(), String> {
    run(effects, vector).map_err(|error| format!("{}: {error}", vector.id))
}

fn run(effects: &Effects, vector: &Vector) -> Result<(), String> {
    let rules = match &vector.rules {
        Some(row) => Rules { places: row.places },
        None => Rules::REFERENCE,
    };
    let requests: Vec<Request> = vector
        .requests
        .iter()
        .map(|row| effects.request(row))
        .collect();
    let before_state = effects.state(&vector.before, rules);
    let before_palette = colours(&vector.before.palette, Palette::BLACK);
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
    let CutOutput {
        state: want_state,
        palette: Palette(want_slots),
    } = match &vector.expected {
        Expected::Applied { state: after } => {
            result.map_err(|why| format!("cut refused: {why:?}"))?;
            check_state(&before_state, &effects.content, rules)
                .map_err(|why| format!("before: a valid State refused, {why:?}"))?;
            CutOutput {
                state: effects.state(after, rules),
                palette: colours(&after.palette, before_palette),
            }
        }
        Expected::Unsupported(_) => {
            if result.is_ok() {
                return Err(format!("cut should have been refused, got {result:?}"));
            }
            CutOutput {
                state: before_state,
                palette: before_palette,
            }
        }
    };
    if state != want_state {
        return Err(format!(
            "places: want {:?}, got {:?}",
            want_state.places, state.places
        ));
    }
    let Palette(slots) = palette;
    let wrong: Vec<String> = slots
        .into_iter()
        .zip(want_slots)
        .enumerate()
        .filter(|(_, (actual, expected))| actual != expected)
        .map(|(number, (actual, expected))| wrong_colour(number, actual, expected))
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
    assert_eq!(
        effects.names.get("Missing"),
        None,
        "no effect is named Missing"
    );
    let _ = vector_file::check_cases(file.vector.iter().map(|vector| named_run(&effects, vector)))
        .expect("every vector case passes");
}

const fn on(step: usize, hold: Frames) -> Cursor {
    Cursor {
        at: At::On(StepIndex(step)),
        hold,
        counter: None,
    }
}

struct RefusalCase {
    id: &'static str,
    cursor: Cursor,
    requests: &'static [Request],
}

const REFUSAL_CASES: &[RefusalCase] = &[
    RefusalCase {
        id: "C-restore-before-later",
        cursor: Cursor {
            at: At::Before(StepIndex(1)),
            ..clip::START
        },
        requests: &[Request::StopAll],
    },
    RefusalCase {
        id: "C-restore-before-longer",
        cursor: Cursor {
            hold: Frames::of::<2>(),
            ..clip::START
        },
        requests: &[],
    },
    RefusalCase {
        id: "C-restore-on-terminal",
        cursor: on(2, Frames::ONE),
        requests: &[],
    },
    RefusalCase {
        id: "C-restore-with-repeat",
        cursor: Cursor {
            counter: Times::new(2),
            ..on(0, Frames::ONE)
        },
        requests: &[],
    },
];

#[test]
fn refused_cursor_leaves_the_whole_cut_as_supplied() {
    let effects = Effects::new(&read_file().effects);
    let effect = effects.reference("Long");
    let authored = effects.content.get(&effect).expect("authored effect");
    let rules = Rules::REFERENCE;
    let supplied_palette = Palette([Colour::new(13).unwrap(); PALETTE_SLOTS]);
    for &RefusalCase {
        id,
        cursor,
        requests,
    } in REFUSAL_CASES
    {
        let places = usize::from(rules.places.get());
        let mut state = ColourEffectsState {
            places: core::iter::once(Place::Running(RunningEffect { effect, cursor }))
                .chain(core::iter::repeat_n(Place::Free, places.saturating_sub(1)))
                .collect(),
        };
        let before = state.clone();
        let mut palette = supplied_palette.clone();
        assert!(!authored.is_admitted(cursor), "{id}");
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
    const LONG_DESTINATION: usize = 10;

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
    let Palette(destinations) = &mut palette;
    destinations[LONG_DESTINATION] = supplied;

    let text = toml::to_string(&state).unwrap();
    let mut restored: ColourEffectsState = toml::from_str(&text).unwrap();
    let mut restored_palette = palette.clone();
    assert_eq!(restored, state);
    check_state(&restored, cut.content, cut.rules).unwrap();
    let running = [
        Place::Running(RunningEffect {
            effect: long,
            cursor: on(0, Frames::of::<3>()),
        }),
        Place::Running(RunningEffect {
            effect: beacon,
            cursor: clip::START,
        }),
    ];
    assert_eq!(restored.places.first_chunk(), Some(&running));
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
            let Palette(slots) = &restored_palette;
            assert_eq!(slots[LONG_DESTINATION], supplied);
        }
    }
    assert_eq!(restored.places.first(), Some(&Place::Free));
    let Palette(slots) = &restored_palette;
    assert_eq!(slots[LONG_DESTINATION], Colour::new(0x2222).unwrap());
}

#[test]
fn replacing_a_look_preserves_widths_timing_order_and_destinations() {
    #[derive(Clone, Copy)]
    struct LookColours {
        original: [u16; 6],
        changed: [u16; 6],
    }

    let effects = Effects::new(&read_file().effects);
    let narrowing = effects.reference("Narrowing");
    let wide = effects.reference("Wide");
    let mut changed_content = effects.content.clone();
    let changed = changed_content.get_mut(&narrowing).unwrap();
    let replacement = [11, 12, 13].map(|bits| Colour::new(bits).unwrap());
    assert_eq!(
        changed.replace_colours(StepIndex(0), replacement.first_chunk::<1>().unwrap()),
        Err(ColourReplacementRefusal::WrongWidth),
    );
    assert_eq!(
        changed.replace_colours(StepIndex(2), &replacement),
        Err(ColourReplacementRefusal::MissingShow),
    );
    assert_eq!(
        changed,
        effects
            .content
            .get(&narrowing)
            .expect("original narrowing effect")
    );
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

    let after_first_frame = LookColours {
        original: [1, 2, 3, 4, 5, 6],
        changed: [1, 2, 3, 11, 12, 13],
    };
    let later_frames = LookColours {
        original: [1, 2, 3, 9, 5, 6],
        changed: [1, 2, 3, 9, 12, 13],
    };
    for colours in [after_first_frame, later_frames, later_frames, later_frames] {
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
            let Palette(mut slots) = before;
            slots
                .get_mut(250..)
                .expect("six destination colours from slot 250")
                .copy_from_slice(&bits.map(|value| Colour::new(value).unwrap()));
            Palette(slots)
        };
        assert_eq!(original_palette, expected(colours.original));
        assert_eq!(changed_palette, expected(colours.changed));
    }
    assert_eq!(
        original_state,
        ColourEffectsState::all_free(original_cut.rules.places)
    );
}
