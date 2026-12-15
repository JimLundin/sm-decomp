use data::assets::zebes::Zebes;
use oracle_record::FrameRecord;
use render::colour_effects::{ColourEffectRef, ColourEffectsState, Place, RunningEffect};
use render::{Colour, Palette};

use super::compare::Observation;
use super::data_failure;
use super::result::Outcome;

const IDS: usize = 0x1e7d;
const POINTERS: usize = 0x1ebd;
const TIMERS: usize = 0x1ecd;
const PALETTE_BUFFER: usize = 0xc000;
const PLACES: u16 = 8;

struct Definition {
    id: u16,
    list: u16,
    first_sample: u16,
    sample_size: u16,
}

const ENGINE_ACCENT: Definition = Definition {
    id: 0xe1a8,
    list: 0xc87a,
    first_sample: 0xc87e,
    sample_size: 6,
};
const CAPTION_BRIGHTENING: Definition = Definition {
    id: 0xe1b0,
    list: 0xc90e,
    first_sample: 0xc912,
    sample_size: 10,
};
const CAPTION_DIMMING: Definition = Definition {
    id: 0xe1b4,
    list: 0xc964,
    first_sample: 0xc968,
    sample_size: 10,
};
const NAVIGATION_LIGHT: Definition = Definition {
    id: 0xe1b8,
    list: 0xc906,
    first_sample: 0xc892,
    sample_size: 8,
};

fn word(wram: &[u8], at: usize) -> Result<u16, Outcome> {
    match wram.get(at..at.saturating_add(2)) {
        Some(&[low, high]) => Ok(u16::from_le_bytes([low, high])),
        _ => Err(data_failure(None, "colour effects WRAM word")),
    }
}

const fn definitions(content: &Zebes) -> [(&'static Definition, ColourEffectRef); 4] {
    [
        (&ENGINE_ACCENT, content.scene.engine_accent),
        (&CAPTION_BRIGHTENING, content.scene.caption.brightening),
        (&CAPTION_DIMMING, content.scene.caption.dimming),
        (&NAVIGATION_LIGHT, content.navigation_light),
    ]
}

pub(crate) fn places(wram: &[u8], content: &Zebes) -> Result<ColourEffectsState, Outcome> {
    places_of(wram, &definitions(content))
}

pub(crate) fn station_places(
    wram: &[u8],
    light: ColourEffectRef,
) -> Result<ColourEffectsState, Outcome> {
    places_of(wram, &[(&NAVIGATION_LIGHT, light)])
}

fn places_of(
    wram: &[u8],
    definitions: &[(&'static Definition, ColourEffectRef)],
) -> Result<ColourEffectsState, Outcome> {
    let mut places = Vec::new();
    for place in 1..=PLACES {
        let slot = usize::from(0x10u16.saturating_sub(place.saturating_mul(2)));
        let id = word(wram, IDS.saturating_add(slot))?;
        if id == 0 {
            places.push(Place::Free);
            continue;
        }
        let &(definition, effect) = definitions
            .iter()
            .find(|(definition, _)| definition.id == id)
            .ok_or_else(|| data_failure(None, "recorded colour effect definition"))?;
        let pointer = word(wram, POINTERS.saturating_add(slot))?;
        let samples_shown = if pointer == definition.list {
            0
        } else {
            pointer
                .checked_sub(definition.first_sample)
                .filter(|offset| offset.checked_rem(definition.sample_size) == Some(0))
                .and_then(|offset| offset.checked_div(definition.sample_size))
                .ok_or_else(|| data_failure(None, "recorded colour effect pointer"))?
        };
        let frames_left = word(wram, TIMERS.saturating_add(slot))?
            .checked_sub(1)
            .ok_or_else(|| data_failure(None, "recorded colour effect timer"))?;
        places.push(Place::Running(RunningEffect {
            effect,
            samples_shown,
            frames_left,
        }));
    }
    Ok(ColourEffectsState { places })
}

fn place_words(state: &ColourEffectsState) -> Vec<u8> {
    state
        .places
        .iter()
        .flat_map(|place| match place {
            Place::Running(running) => {
                [running.effect.0, running.samples_shown, running.frames_left]
            }
            Place::Free => [0; 3],
        })
        .flat_map(u16::to_le_bytes)
        .collect()
}

pub(crate) fn seed_palette(seed: &FrameRecord, source: &str) -> Result<Palette, Outcome> {
    let bad = || data_failure(Some(seed.index), source);
    let mut palette = Palette([Colour::BLACK; render::PALETTE_SLOTS]);
    if seed.cgram.len() != palette.0.len() {
        return Err(bad());
    }
    for (slot, &word) in palette.0.iter_mut().zip(&seed.cgram) {
        *slot = Colour::new(word).ok_or_else(bad)?;
    }
    Ok(palette)
}

fn observations(state: &ColourEffectsState, palette: Vec<u8>) -> Vec<Observation> {
    Vec::from([
        Observation {
            field: "colour-effects.places".to_owned(),
            bytes: place_words(state),
        },
        Observation {
            field: "colour-effects.palette".to_owned(),
            bytes: palette,
        },
    ])
}

pub(crate) fn expected(wram: &[u8], content: &Zebes) -> Result<Vec<Observation>, Outcome> {
    let palette = wram
        .get(PALETTE_BUFFER..PALETTE_BUFFER.saturating_add(512))
        .ok_or_else(|| data_failure(None, "recorded palette buffer"))?;
    Ok(observations(&places(wram, content)?, palette.to_vec()))
}

pub(crate) fn actual(state: &game::production::played::zebes::State) -> Vec<Observation> {
    let colours = &state.colours;
    observations(
        &colours.effects,
        colours
            .palette
            .0
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect(),
    )
}
