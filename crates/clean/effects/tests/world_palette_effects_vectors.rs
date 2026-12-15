#![cfg(test)]

use core::num;
use std::collections::BTreeMap;

use effects::palette::{Cut, Request, Rules, check_state, play_cut};
use render::colour_effects::{
    BrokenContent, ColourEffect, ColourEffectRef, ColourEffectsState, ColourSample, EffectContent,
    EffectEnd, Place, RunningEffect,
};
use render::{Colour, PALETTE_SLOTS, Palette};
use serde::Deserialize;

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
    end: EffectEnd,
    samples: Vec<SampleRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SampleRow {
    frames: num::NonZeroU16,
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
            let samples = row
                .samples
                .iter()
                .map(|sample| ColourSample::new(sample.frames, sample.colours.clone()).unwrap())
                .collect();
            let effect = ColourEffect::new(row.first, samples, row.end).unwrap();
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
                samples_shown,
                frames_left,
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
        match (&row.start, row.stop) {
            (Some(name), None) => Request::Start(self.reference(name)),
            (None, Some(true)) => Request::StopAll,
            _ => panic!("a request is {{ start = .. }} or {{ stop = true }}"),
        }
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

#[test]
fn the_state_saves_and_restores_whole() {
    let mut state = ColourEffectsState::all_free(Rules::REFERENCE.places);
    state.places[1] = Place::Running(RunningEffect {
        effect: ColourEffectRef(3),
        samples_shown: 2,
        frames_left: 1,
    });
    let text = toml::to_string(&state).unwrap();
    let restored: ColourEffectsState = toml::from_str(&text).unwrap();
    assert_eq!(restored, state);
}

#[test]
fn content_that_breaks_a_bound_cannot_be_built() {
    let duration = num::NonZeroU16::MIN;
    assert_eq!(
        ColourSample::new(duration, Vec::new()),
        Err(BrokenContent::NoColours)
    );
    assert_eq!(
        ColourEffect::new(0, Vec::new(), EffectEnd::Ends),
        Err(BrokenContent::NoSamples)
    );
    let two = ColourSample::new(
        duration,
        Vec::from_iter(std::iter::repeat_n(Colour::BLACK, 2)),
    )
    .unwrap();
    assert_eq!(
        ColourEffect::new(255, vec![two.clone()], EffectEnd::Ends),
        Err(BrokenContent::PastTheLastColour)
    );
    let fits = ColourEffect::new(254, Vec::from([two]), EffectEnd::StartsOver).unwrap();
    let text = toml::to_string(&fits).unwrap();
    let restored: ColourEffect = toml::from_str(&text).unwrap();
    assert_eq!(restored, fits);
    let broken = text.replace("first_colour = 254", "first_colour = 255");
    assert!(toml::from_str::<ColourEffect>(&broken).is_err());
}
