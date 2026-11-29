//! Independent recorded places and palette of the original's palette effect objects.

use data::assets::zebes::Zebes;
use oracle_record::FrameRecord;
use types::colour_effects::{ColourEffectRef, ColourEffectsState, Place, RunningEffect};
use types::{Colour, Palette};

use super::compare::Observation;
use super::data_failure;
use super::result::Outcome;

/// The object IDs, eight words; slot `0Eh` is place 1 and slot 0 is place 8.
const IDS: usize = 0x1e7d;
/// The instruction pointers.
const POINTERS: usize = 0x1ebd;
/// The instruction timers.
const TIMERS: usize = 0x1ecd;
/// The palette buffer the objects write, 256 words.
const PALETTE_BUFFER: usize = 0xc000;
const PLACES: u16 = 8;

/// One recorded object definition: its list start, its first sample and the sample size.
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

/// The recorded definitions, named by the references the imported content gives them.
const fn definitions(content: &Zebes) -> [(&'static Definition, ColourEffectRef); 4] {
    [
        (&ENGINE_ACCENT, content.scene.engine_accent),
        (&CAPTION_BRIGHTENING, content.scene.caption.brightening),
        (&CAPTION_DIMMING, content.scene.caption.dimming),
        (&NAVIGATION_LIGHT, content.navigation_light),
    ]
}

/// The eight recorded places, place 1 first.
pub(super) fn places(wram: &[u8], content: &Zebes) -> Result<ColourEffectsState, Outcome> {
    places_of(wram, &definitions(content))
}

/// The eight recorded places while the station runs, where the navigation light is the only
/// effect the content names.
pub(super) fn station_places(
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

/// Each place as its effect's reference, samples shown and frames left; a free place is zeros.
/// The model refuses a State that doesn't hold the rules' places, so they are read as they are.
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

/// A seed's CGRAM as the palette the colour effects write.
pub(super) fn seed_palette(seed: &FrameRecord, source: &str) -> Result<Palette, Outcome> {
    let bad = || data_failure(Some(seed.index), source);
    let mut palette = Palette([Colour::BLACK; types::PALETTE_SLOTS]);
    if seed.cgram.len() != palette.0.len() {
        return Err(bad());
    }
    for (slot, &word) in palette.0.iter_mut().zip(&seed.cgram) {
        *slot = Colour::new(word).ok_or_else(bad)?;
    }
    Ok(palette)
}

fn observations(state: &ColourEffectsState, palette: Vec<u8>) -> Vec<Observation> {
    vec![
        Observation {
            field: "colour-effects.places".to_owned(),
            bytes: place_words(state),
        },
        Observation {
            field: "colour-effects.palette".to_owned(),
            bytes: palette,
        },
    ]
}

/// The recorded places and palette buffer after a cut.
pub(super) fn expected(wram: &[u8], content: &Zebes) -> Result<Vec<Observation>, Outcome> {
    let palette = wram
        .get(PALETTE_BUFFER..PALETTE_BUFFER.saturating_add(512))
        .ok_or_else(|| data_failure(None, "recorded palette buffer"))?;
    Ok(observations(&places(wram, content)?, palette.to_vec()))
}

/// The production flight's places and palette.
pub(super) fn actual(state: &game::production::played::zebes::State) -> Vec<Observation> {
    let colours = &state.colours.0;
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
