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

#[derive(Clone, Copy)]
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

#[derive(Clone, Copy)]
struct EffectDefinition {
    recording: Definition,
    played: ColourEffectRef,
}

impl EffectDefinition {
    const fn new(recording: Definition, played: ColourEffectRef) -> Self {
        Self { recording, played }
    }
}

const fn definitions(content: &Zebes) -> [EffectDefinition; 4] {
    [
        EffectDefinition::new(ENGINE_ACCENT, content.scene.engine_accent),
        EffectDefinition::new(CAPTION_BRIGHTENING, content.scene.caption.brightening),
        EffectDefinition::new(CAPTION_DIMMING, content.scene.caption.dimming),
        EffectDefinition::new(NAVIGATION_LIGHT, content.art.navigation_light),
    ]
}

pub(crate) fn places(wram: &[u8], content: &Zebes) -> Result<ColourEffectsState, Outcome> {
    places_of(wram, &definitions(content))
}

pub(crate) fn station_places(
    wram: &[u8],
    light: ColourEffectRef,
) -> Result<ColourEffectsState, Outcome> {
    places_of(wram, &[EffectDefinition::new(NAVIGATION_LIGHT, light)])
}

fn places_of(wram: &[u8], definitions: &[EffectDefinition]) -> Result<ColourEffectsState, Outcome> {
    let places: Result<Vec<Place>, Outcome> = (0..PLACES)
        .rev()
        .map(|index| read_place(wram, definitions, index))
        .collect();
    Ok(ColourEffectsState { places: places? })
}

fn read_place(wram: &[u8], definitions: &[EffectDefinition], index: u16) -> Result<Place, Outcome> {
    let slot = usize::from(index).saturating_mul(2);
    let id = word(wram, IDS.saturating_add(slot))?;
    match id {
        0 => Ok(Place::Free),
        _ => {
            let definition = definitions
                .iter()
                .find(|definition| definition.recording.id == id)
                .ok_or_else(|| data_failure(None, "recorded colour effect definition"))?;
            let pointer = word(wram, POINTERS.saturating_add(slot))?;
            let hold = Frames::new(word(wram, TIMERS.saturating_add(slot))?)
                .ok_or_else(|| data_failure(None, "recorded colour effect timer"))?;
            let at = definition.recording.shown(pointer, hold)?;
            Ok(Place::Running(RunningEffect {
                effect: definition.played,
                cursor: Cursor {
                    at,
                    hold,
                    counter: None,
                },
            }))
        }
    }
}

impl Definition {
    fn shown(&self, pointer: u16, hold: Frames) -> Result<At, Outcome> {
        if pointer == self.list && hold == Frames::ONE {
            Ok(clip::START.at)
        } else {
            self.sampled(pointer, hold)
        }
    }

    fn sampled(&self, pointer: u16, hold: Frames) -> Result<At, Outcome> {
        if hold.get() > self.hold {
            Err(data_failure(None, "recorded colour effect timer"))
        } else {
            pointer
                .checked_sub(self.first_sample)
                .filter(|offset| offset.checked_rem(self.sample_size) == Some(0))
                .and_then(|offset| offset.checked_div(self.sample_size))
                .filter(|shown| (1..=self.samples).contains(shown))
                .map(|shown| At::On(StepIndex(usize::from(shown.saturating_sub(1)))))
                .ok_or_else(|| data_failure(None, "recorded colour effect pointer"))
        }
    }
}

fn validate(place: &Place) -> Result<(), Outcome> {
    let Place::Running(running) = place else {
        return Ok(());
    };
    if running.effect == render::colour_effects::ColourEffectRef(0) {
        Err(data_failure(None, "played colour effect identifier"))
    } else {
        check_cursor(running.cursor)
    }
}

fn check_cursor(cursor: Cursor) -> Result<(), Outcome> {
    match cursor.at {
        At::Before(_) => {
            if cursor == clip::START {
                Ok(())
            } else {
                Err(cursor_failure())
            }
        }
        At::On(StepIndex(index)) => {
            if cursor.counter.is_none() && index < usize::from(u16::MAX) {
                Ok(())
            } else {
                Err(cursor_failure())
            }
        }
    }
}

fn cursor_failure() -> Outcome {
    data_failure(None, "played colour effect cursor")
}

pub(crate) fn seed_palette(seed: &FrameRecord, source: &str) -> Result<Palette, Outcome> {
    let colours = seed
        .cgram
        .iter()
        .map(|&word| Colour::new(word).ok_or_else(|| data_failure(Some(seed.index), source)))
        .collect::<Result<Vec<Colour>, Outcome>>()?;
    let slots: [Colour; render::PALETTE_SLOTS] = colours
        .try_into()
        .map_err(|_| data_failure(Some(seed.index), source))?;
    Ok(Palette(slots))
}

fn observations(places: &[Place], palette: Vec<u8>) -> Result<Vec<Observation>, Outcome> {
    Ok(Vec::from([
        Observation::encoded("colour-effects.places", places)?,
        Observation {
            field: "colour-effects.palette".to_owned(),
            bytes: palette,
        },
    ]))
}

pub(crate) fn expected(wram: &[u8], content: &Zebes) -> Result<Vec<Observation>, Outcome> {
    let palette = wram
        .get(PALETTE_BUFFER..PALETTE_BUFFER.saturating_add(512))
        .ok_or_else(|| data_failure(None, "recorded palette buffer"))?;
    observations(&places(wram, content)?.places, palette.to_vec())
}

pub(crate) fn actual(
    state: &game::production::played::zebes::State,
) -> Result<Vec<Observation>, Outcome> {
    let colours = &state.colours;
    for place in &colours.effects.places {
        validate(place)?;
    }
    let render::Palette(palette) = &colours.palette;
    observations(
        &colours.effects.places,
        palette
            .iter()
            .flat_map(|colour| colour.bits().to_le_bytes())
            .collect(),
    )
}

#[cfg(test)]
mod tests;
