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
    requests: Vec<RequestRow>,
    frames: u8,
    rules: Option<RulesRow>,
    before: Snapshot,
    expected: Expected,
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
enum PlaceRow {
    Free,
    Running(RunningRow),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunningRow {
    effect: String,
    shown: u16,
    left: u16,
}

struct Effects {
    content: EffectContent,
    names: Vec<String>,
}

fn reference_at(index: usize) -> ColourEffectRef {
    ColourEffectRef(u16::try_from(index).unwrap())
}

const MISSING: ColourEffectRef = ColourEffectRef(u16::MAX);

fn effect(row: &EffectRow) -> ColourEffect {
    let shows = row
        .samples
        .iter()
        .map(|sample| clip::show(sample.colours.clone(), sample.frames));
    let ending = match row.end {
        EndingRow::Ends => Step::End,
        EndingRow::StartsOver => Step::Goto(StepIndex(0)),
    };
    let program = Program(shows.chain([ending]).collect());
    ColourEffect::new(row.first, program).unwrap()
}

impl Effects {
    fn new(rows: &BTreeMap<String, EffectRow>) -> Self {
        let names = rows.keys().cloned().collect();
        let content = rows
            .values()
            .enumerate()
            .map(|(index, row)| (reference_at(index), effect(row)))
            .collect();
        Self { content, names }
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|known| known == name)
    }

    fn reference(&self, name: &str) -> ColourEffectRef {
        if name == "Missing" {
            MISSING
        } else {
            let found = self.position(name);
            assert_ne!(found, None, "no effect {name}");
            reference_at(found.unwrap())
        }
    }

    fn place(&self, row: &PlaceRow) -> Place {
        match row {
            PlaceRow::Free => Place::Free,
            PlaceRow::Running(running) => Place::Running(RunningEffect {
                effect: self.reference(&running.effect),
                cursor: observed_cursor(running.shown, running.left),
            }),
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
        slots
            .get_mut(usize::from(number))
            .expect("a listed palette slot")
            .clone_from(&colour);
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

fn rules_of(vector: &Vector) -> Rules {
    match &vector.rules {
        Some(row) => Rules { places: row.places },
        None => Rules::REFERENCE,
    }
}

fn run(effects: &Effects, vector: &Vector) -> Result<(), String> {
    let rules = rules_of(vector);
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
            requests,
            finished_frames: vector.frames,
        },
    );
    let want = wanted_output(
        effects,
        vector,
        result,
        CutOutput {
            state: before_state,
            palette: before_palette,
        },
    )?;
    check_output(CutOutput { state, palette }, want)
}

fn wanted_output(
    effects: &Effects,
    vector: &Vector,
    result: Result<(), Unsupported>,
    before: CutOutput,
) -> Result<CutOutput, String> {
    let rules = rules_of(vector);
    match &vector.expected {
        Expected::Applied { state: after } => {
            result.map_err(|why| format!("cut refused: {why:?}"))?;
            check_state(&before.state, &effects.content, rules)
                .map_err(|why| format!("before: a valid State refused, {why:?}"))?;
            Ok(CutOutput {
                state: effects.state(after, rules),
                palette: colours(&after.palette, before.palette),
            })
        }
        Expected::Unsupported(_) => match result {
            Ok(()) => Err(String::from("cut should have been refused, got Ok(())")),
            Err(_) => Ok(before),
        },
    }
}

fn check_output(got: CutOutput, want: CutOutput) -> Result<(), String> {
    let CutOutput {
        state: want_state,
        palette: want_palette,
    } = want;
    if got.state == want_state {
        check_palette(got.palette, want_palette)
    } else {
        Err(format!(
            "places: want {:?}, got {:?}",
            want_state.places, got.state.places
        ))
    }
}

fn check_palette(Palette(slots): Palette, Palette(want_slots): Palette) -> Result<(), String> {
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
        effects.position("Missing"),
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
    request: Option<Request>,
}

const REFUSAL_CASES: &[RefusalCase] = &[
    RefusalCase {
        id: "C-restore-before-later",
        cursor: Cursor {
            at: At::Before(StepIndex(1)),
            ..clip::START
        },
        request: Some(Request::StopAll),
    },
    RefusalCase {
        id: "C-restore-before-longer",
        cursor: Cursor {
            hold: Frames::of::<2>(),
            ..clip::START
        },
        request: None,
    },
    RefusalCase {
        id: "C-restore-on-terminal",
        cursor: on(2, Frames::ONE),
        request: None,
    },
    RefusalCase {
        id: "C-restore-with-repeat",
        cursor: Cursor {
            counter: Times::new(2),
            ..on(0, Frames::ONE)
        },
        request: None,
    },
];

#[test]
fn refused_cursor_leaves_the_whole_cut_as_supplied() {
    let effects = Effects::new(&read_file().effects);
    let effect = effects.reference("Long");
    let authored = effects.content.get(&effect).expect("authored effect");
    let rules = Rules::REFERENCE;
    let supplied_colour = Colour::new(13).unwrap();
    let supplied_palette = Palette([supplied_colour; PALETTE_SLOTS]);
    for &RefusalCase {
        id,
        cursor,
        request,
    } in REFUSAL_CASES
    {
        let mut state = running_first(RunningEffect { effect, cursor }, rules);
        let before = state.clone();
        let mut palette = supplied_palette.clone();
        assert_eq!(
            Some(cursor).filter(|&refused| authored.can_admit(refused)),
            None,
            "{id}"
        );
        let result = play_cut(
            &mut state,
            &mut palette,
            Cut {
                content: &effects.content,
                rules,
                requests: Vec::from_iter(request),
                finished_frames: 1,
            },
        );
        assert_eq!(result, Err(Unsupported::InvalidPlace(1)), "{id}");
        assert_eq!(state, before, "{id}");
        assert_eq!(palette, supplied_palette, "{id}");
    }
}

fn running_first(running: RunningEffect, rules: Rules) -> ColourEffectsState {
    let places = usize::from(rules.places.get());
    ColourEffectsState {
        places: core::iter::once(Place::Running(running))
            .chain(core::iter::repeat_n(Place::Free, places.saturating_sub(1)))
            .collect(),
    }
}

const LONG_DESTINATION: usize = 10;

fn long_then_beacon(
    cut: &Cut<'_>,
    long: ColourEffectRef,
    beacon: ColourEffectRef,
    supplied: Colour,
) -> CutOutput {
    let mut state = ColourEffectsState::all_free(cut.rules.places);
    let mut palette = Palette([supplied; PALETTE_SLOTS]);
    play_cut(
        &mut state,
        &mut palette,
        Cut {
            content: cut.content,
            rules: cut.rules,
            requests: Vec::from([Request::Start(long)]),
            finished_frames: 3,
        },
    )
    .unwrap();
    play_cut(
        &mut state,
        &mut palette,
        Cut {
            requests: Vec::from([Request::Start(beacon)]),
            ..cut.clone()
        },
    )
    .unwrap();
    let Palette(destinations) = &mut palette;
    destinations[LONG_DESTINATION] = supplied;
    CutOutput { state, palette }
}

#[test]
fn restored_places_continue_with_their_stored_cursors() {
    let effects = Effects::new(&read_file().effects);
    let long = effects.reference("Long");
    let beacon = effects.reference("Beacon");
    let cut = Cut {
        content: &effects.content,
        rules: Rules::REFERENCE,
        requests: Vec::new(),
        finished_frames: 0,
    };
    let supplied = Colour::new(5).unwrap();
    let CutOutput { state, palette } = long_then_beacon(&cut, long, beacon, supplied);
    let text = toml::to_string(&state).unwrap();
    let restored: ColourEffectsState = toml::from_str(&text).unwrap();
    let restored_palette = palette.clone();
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
    continue_together(
        &cut,
        CutOutput { state, palette },
        CutOutput {
            state: restored,
            palette: restored_palette,
        },
        supplied,
    );
}

fn continue_together(
    cut: &Cut<'_>,
    original: CutOutput,
    restored_output: CutOutput,
    supplied: Colour,
) {
    let CutOutput {
        mut state,
        mut palette,
    } = original;
    let CutOutput {
        state: mut restored,
        palette: mut restored_palette,
    } = restored_output;
    for finished_frames in [0, 1, 2, 1, 1, 1] {
        let next = Cut {
            finished_frames,
            ..cut.clone()
        };
        play_cut(&mut state, &mut palette, next.clone()).unwrap();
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

fn replaced_narrowing(effects: &Effects, narrowing: ColourEffectRef) -> EffectContent {
    let original = effects
        .content
        .get(&narrowing)
        .expect("original narrowing effect");
    let replacement = [11, 12, 13].map(|bits| Colour::new(bits).unwrap());
    assert_eq!(
        original.with_colours(StepIndex(0), replacement.first_chunk::<1>().unwrap()),
        Err(ColourReplacementRefusal::WrongWidth),
    );
    assert_eq!(
        original.with_colours(StepIndex(2), &replacement),
        Err(ColourReplacementRefusal::MissingShow),
    );
    let changed = original.with_colours(StepIndex(0), &replacement).unwrap();
    let mut changed_content = effects.content.clone();
    let _ = changed_content.insert(narrowing, changed);
    changed_content
}

#[derive(Clone, Copy)]
struct LookColours {
    original: [u16; 6],
    changed: [u16; 6],
}

const AFTER_FIRST_FRAME: LookColours = LookColours {
    original: [1, 2, 3, 4, 5, 6],
    changed: [1, 2, 3, 11, 12, 13],
};

const LATER_FRAMES: LookColours = LookColours {
    original: [1, 2, 3, 9, 5, 6],
    changed: [1, 2, 3, 9, 12, 13],
};

fn started(cut: &Cut<'_>, before: &Palette) -> CutOutput {
    let mut state = ColourEffectsState::all_free(cut.rules.places);
    let mut palette = before.clone();
    play_cut(&mut state, &mut palette, cut.clone()).unwrap();
    CutOutput { state, palette }
}

fn play_one_frame(cut: &Cut<'_>, output: &mut CutOutput) {
    play_cut(
        &mut output.state,
        &mut output.palette,
        Cut {
            content: cut.content,
            rules: cut.rules,
            requests: Vec::new(),
            finished_frames: 1,
        },
    )
    .unwrap();
}

fn palette_with(before: &Palette, bits: [u16; 6]) -> Palette {
    let Palette(mut slots) = before.clone();
    slots
        .get_mut(250..)
        .expect("six destination colours from slot 250")
        .copy_from_slice(&bits.map(|value| Colour::new(value).unwrap()));
    Palette(slots)
}

#[test]
fn replacing_a_look_preserves_widths_timing_order_and_destinations() {
    let effects = Effects::new(&read_file().effects);
    let narrowing = effects.reference("Narrowing");
    let wide = effects.reference("Wide");
    let changed_content = replaced_narrowing(&effects, narrowing);

    let original_cut = Cut {
        content: &effects.content,
        rules: Rules::REFERENCE,
        requests: Vec::from([Request::Start(wide), Request::Start(narrowing)]),
        finished_frames: 0,
    };
    let changed_cut = Cut {
        content: &changed_content,
        ..original_cut.clone()
    };
    let before_colour = Colour::new(7).unwrap();
    let before = Palette([before_colour; PALETTE_SLOTS]);
    let mut original = started(&original_cut, &before);
    let mut changed = started(&changed_cut, &before);
    assert_eq!(original.state, changed.state);
    assert_eq!(original.palette, before);
    assert_eq!(changed.palette, before);

    for colours in [AFTER_FIRST_FRAME, LATER_FRAMES, LATER_FRAMES, LATER_FRAMES] {
        play_one_frame(&original_cut, &mut original);
        play_one_frame(&changed_cut, &mut changed);
        assert_eq!(original.state, changed.state);
        assert_eq!(original.palette, palette_with(&before, colours.original));
        assert_eq!(changed.palette, palette_with(&before, colours.changed));
    }
    assert_eq!(
        original.state,
        ColourEffectsState::all_free(original_cut.rules.places)
    );
}
