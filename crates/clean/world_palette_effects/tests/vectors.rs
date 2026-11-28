//! Runs every vector of `scenarios/vectors/world-palette-effects.toml` through the model, and
//! checks the catalogue against the entries the vectors exercise.

#[cfg(test)]
mod vectors {
    use std::collections::{BTreeMap, BTreeSet};

    use serde::Deserialize;
    use types::colour_effects::{
        ColourEffect, ColourEffectsState, ColourSample, EffectContent, EffectEnd, Place,
        RunningEffect, SampleDuration,
    };
    use types::zebes::ColourEffectRef;
    use types::{Checked, Colour, PALETTE_SLOTS, Palette};
    use world_palette_effects::catalogue::{BehaviourId, catalogue};
    use world_palette_effects::{PlaceCount, Request, Rules, play_cut};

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
        frames: SampleDuration,
        colours: Vec<Colour>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        id: String,
        #[expect(
            dead_code,
            reason = "the source says where a vector came from, not what it checks"
        )]
        source: String,
        entries: Vec<String>,
        #[serde(default)]
        requests: Vec<RequestRow>,
        #[serde(default = "one_frame")]
        frames: u8,
        rules: Option<RulesRow>,
        #[serde(default)]
        unsupported: bool,
        before: Snapshot,
        after: Option<Snapshot>,
    }

    const fn one_frame() -> u8 {
        1
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RulesRow {
        places: u8,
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
        shown: Option<usize>,
        held: Option<u16>,
    }

    /// The vectors' effects, each given a reference by its name; "Missing" gets one the content
    /// lacks.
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
                    .map(|sample| ColourSample {
                        duration: sample.frames,
                        colours: sample.colours.clone(),
                    })
                    .collect();
                let effect = ColourEffect {
                    first_colour: row.first,
                    samples,
                    end: row.end,
                };
                content.insert(reference, effect);
                names.insert(name.clone(), reference);
            }
            Self { content, names }
        }

        fn reference(&self, name: &str) -> ColourEffectRef {
            match name {
                "Missing" => MISSING,
                _ => *self
                    .names
                    .get(name)
                    .unwrap_or_else(|| panic!("no effect {name}")),
            }
        }

        fn place(&self, row: &PlaceRow) -> Place {
            match (&row.effect, row.shown, row.held) {
                (None, None, None) => Place::Free,
                (Some(name), Some(samples_shown), Some(frames_held)) => {
                    Place::Running(RunningEffect {
                        effect: self.reference(name),
                        samples_shown,
                        frames_held,
                    })
                }
                _ => panic!("a place is {{}} or has effect, shown and held"),
            }
        }

        fn state(&self, snapshot: &Snapshot) -> ColourEffectsState {
            ColourEffectsState {
                places: snapshot.places.iter().map(|row| self.place(row)).collect(),
            }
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

    /// The places with the free ones past the last running place left off: places past the list's
    /// end are free.
    fn running_places(state: &ColourEffectsState) -> Vec<Place> {
        let mut places = state.places.clone();
        while places.last() == Some(&Place::Free) {
            places.pop();
        }
        places
    }

    fn behaviour_id(entry: &str) -> BehaviourId {
        match entry {
            "EffectStarts" => BehaviourId::EffectStarts,
            "SampleShows" => BehaviourId::SampleShows,
            "AfterTheLastSample" => BehaviourId::AfterTheLastSample,
            "RefusedInput" => BehaviourId::RefusedInput,
            _ => panic!("no spec entry {entry}"),
        }
    }

    fn read_file() -> VectorFile {
        let text = vector_file::read("world-palette-effects").unwrap();
        toml::from_str(&text).unwrap()
    }

    /// Plays one vector, returning what it got wrong.
    fn run(effects: &Effects, vector: &Vector) -> Result<(), String> {
        let rules = vector.rules.as_ref().map_or(Rules::REFERENCE, |row| Rules {
            places: PlaceCount::new(row.places).unwrap(),
        });
        let requests: Vec<Request> = vector
            .requests
            .iter()
            .map(|row| effects.request(row))
            .collect();
        let before_state = effects.state(&vector.before);
        let before_palette = colours(
            &vector.before.palette,
            Palette([Colour::BLACK; PALETTE_SLOTS]),
        );
        let mut state = before_state.clone();
        let mut palette = before_palette.clone();
        let result = play_cut(
            &mut state,
            &effects.content,
            rules,
            &requests,
            vector.frames,
            &mut palette,
        );
        let (want_state, want_palette, want_refused) = match (&vector.after, vector.unsupported) {
            (Some(after), false) => (
                effects.state(after),
                colours(&after.palette, before_palette),
                false,
            ),
            (None, true) => (before_state, before_palette, true),
            _ => return Err("a vector has an after or is unsupported, not both".into()),
        };
        if result.is_err() != want_refused {
            return Err(format!("refused: want {want_refused}, got {result:?}"));
        }
        if running_places(&state) != running_places(&want_state) {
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
    fn every_entry_checked_by_vectors_is_exercised() {
        let file = read_file();
        let exercised: BTreeSet<usize> = file
            .vector
            .iter()
            .flat_map(|vector| vector.entries.iter())
            .map(|entry| enum_map::Enum::into_usize(behaviour_id(entry)))
            .collect();
        for (id, behaviour) in catalogue() {
            assert_eq!(behaviour.id, id);
            if behaviour.checked == Checked::ByVectors {
                assert!(
                    exercised.contains(&enum_map::Enum::into_usize(id)),
                    "{id:?} has no vector"
                );
            }
        }
    }

    #[test]
    fn the_state_saves_and_restores_whole() {
        let state = ColourEffectsState {
            places: vec![
                Place::Free,
                Place::Running(RunningEffect {
                    effect: ColourEffectRef(3),
                    samples_shown: 2,
                    frames_held: 1,
                }),
            ],
        };
        let text = toml::to_string(&state).unwrap();
        let restored: ColourEffectsState = toml::from_str(&text).unwrap();
        assert_eq!(restored, state);
    }
}
