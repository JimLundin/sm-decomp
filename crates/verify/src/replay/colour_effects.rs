use data::assets::zebes::Zebes;
use oracle_record::FrameRecord;
use render::colour_effects::{ColourEffectRef, ColourEffectsState, Place, RunningEffect};
use render::{Colour, Palette};
use types::program::{At, Cursor, Frames, StepIndex, clip};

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
    samples: u16,
    hold: u16,
}

const ENGINE_ACCENT: Definition = Definition {
    id: 0xe1a8,
    list: 0xc87a,
    first_sample: 0xc87e,
    sample_size: 6,
    samples: 2,
    hold: 1,
};
const CAPTION_BRIGHTENING: Definition = Definition {
    id: 0xe1b0,
    list: 0xc90e,
    first_sample: 0xc912,
    sample_size: 10,
    samples: 8,
    hold: 3,
};
const CAPTION_DIMMING: Definition = Definition {
    id: 0xe1b4,
    list: 0xc964,
    first_sample: 0xc968,
    sample_size: 10,
    samples: 8,
    hold: 3,
};
const NAVIGATION_LIGHT: Definition = Definition {
    id: 0xe1b8,
    list: 0xc906,
    first_sample: 0xc892,
    sample_size: 8,
    samples: 14,
    hold: 4,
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
    let places = recorded(wram, definitions)?
        .into_iter()
        .map(Recorded::seed)
        .collect();
    Ok(ColourEffectsState { places })
}

/// Read the observed sample count independently of the engine's cursor.
enum Recorded {
    Free,
    Running {
        effect: ColourEffectRef,
        shown: u16,
        hold: Frames,
    },
}

impl Recorded {
    fn seed(self) -> Place {
        let Self::Running {
            effect,
            shown,
            hold,
        } = self
        else {
            return Place::Free;
        };
        let at = match shown {
            0 => clip::START.at,
            count => At::On(StepIndex(usize::from(count.saturating_sub(1)))),
        };
        Place::Running(RunningEffect {
            effect,
            cursor: Cursor {
                at,
                hold,
                counter: None,
            },
        })
    }

    const fn words(self) -> [u16; 3] {
        match self {
            Self::Free => [0; 3],
            Self::Running {
                effect,
                shown,
                hold,
            } => [effect.0, shown, hold.get().saturating_sub(1)],
        }
    }
}

fn recorded(
    wram: &[u8],
    definitions: &[(&Definition, ColourEffectRef)],
) -> Result<Vec<Recorded>, Outcome> {
    let mut places = Vec::new();
    for index in (0..PLACES).rev() {
        let slot = usize::from(index).saturating_mul(2);
        let id = word(wram, IDS.saturating_add(slot))?;
        if id == 0 {
            places.push(Recorded::Free);
            continue;
        }
        let &(definition, effect) = definitions
            .iter()
            .find(|(definition, _)| definition.id == id)
            .ok_or_else(|| data_failure(None, "recorded colour effect definition"))?;
        let pointer = word(wram, POINTERS.saturating_add(slot))?;
        let hold = Frames::new(word(wram, TIMERS.saturating_add(slot))?)
            .ok_or_else(|| data_failure(None, "recorded colour effect timer"))?;
        let shown = definition.shown(pointer, hold)?;
        places.push(Recorded::Running {
            effect,
            shown,
            hold,
        });
    }
    Ok(places)
}

impl Definition {
    fn shown(&self, pointer: u16, hold: Frames) -> Result<u16, Outcome> {
        if pointer == self.list && hold == Frames::ONE {
            return Ok(0);
        }
        if hold.get() > self.hold {
            return Err(data_failure(None, "recorded colour effect timer"));
        }
        pointer
            .checked_sub(self.first_sample)
            .filter(|offset| offset.checked_rem(self.sample_size) == Some(0))
            .and_then(|offset| offset.checked_div(self.sample_size))
            .filter(|shown| (1..=self.samples).contains(shown))
            .ok_or_else(|| data_failure(None, "recorded colour effect pointer"))
    }
}

fn actual_words(place: &Place) -> Result<[u16; 3], Outcome> {
    let Place::Running(running) = place else {
        return Ok([0; 3]);
    };
    if running.effect.0 == 0 {
        return Err(data_failure(None, "played colour effect identifier"));
    }
    let cursor = running.cursor;
    let shown = match cursor.at {
        At::Before(_) if cursor == clip::START => Some(0),
        At::On(index) if cursor.counter.is_none() => u16::try_from(index.next().0).ok(),
        At::Before(_) | At::On(_) => None,
    }
    .ok_or_else(|| data_failure(None, "played colour effect cursor"))?;
    Ok([running.effect.0, shown, cursor.hold.get().saturating_sub(1)])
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

fn observations(places: Vec<u8>, palette: Vec<u8>) -> Vec<Observation> {
    Vec::from([
        Observation {
            field: "colour-effects.places".to_owned(),
            bytes: places,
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
    let places = recorded(wram, &definitions(content))?
        .into_iter()
        .flat_map(Recorded::words)
        .flat_map(u16::to_le_bytes)
        .collect();
    Ok(observations(places, palette.to_vec()))
}

pub(crate) fn actual(
    state: &game::production::played::zebes::State,
) -> Result<Vec<Observation>, Outcome> {
    let colours = &state.colours;
    let mut places = Vec::new();
    for place in &colours.effects.places {
        places.extend(actual_words(place)?.into_iter().flat_map(u16::to_le_bytes));
    }
    Ok(observations(
        places,
        colours
            .palette
            .0
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect(),
    ))
}

#[cfg(test)]
mod tests;
