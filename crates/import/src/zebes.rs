//! Read the flight's art, placements and palette samples at the ROM boundary.

use std::num::NonZeroU16;

use crate::frames::SheetBuilder;
use crate::reader::{Place, Reader, Refused, Why};
use crate::rom::Lorom;
use data::assets::zebes::{
    CaptionContent, CaptionHolds, Colour, ColourEffect, ColourEffectRef, ColourSample,
    DrawingPages, EffectContent, EffectEnd, PageRefs, PaletteRef, PixelPoint, PlacedPicture,
    PlanetPictures, SpriteGraphicsRef, SpritePictureRef, StarField, TileGraphicsRef, TileMapRef,
    Zebes, ZebesScene,
};
use data::spritemap::Spritemap;

const SCENE: u8 = 0x8b;
const PALETTES: u8 = 0x8d;
const DRAW_ORDER: [(u16, u16); 7] = [
    (0xc83b, 0xccad),
    (0xc943, 0xcd85),
    (0xc957, 0xcd8d),
    (0xc96b, 0xcd95),
    (0xc97f, 0xcd9d),
    (0xc992, 0xccc3),
    (0xc9e6, 0xccd7),
];

/// Import the gunship and planet art, the placed pictures, and their colour effects.
///
/// # Errors
/// Fails if the original's art and tables cannot supply the declared scene content.
pub fn import(rom: Lorom<'_>) -> Result<Zebes, Refused> {
    let read = Reader::new(rom, "Zebes flight");
    let mut sheet = SheetBuilder::new(read);
    let placements = DRAW_ORDER
        .into_iter()
        .zip(1u16..)
        .map(|((init, list), id)| picture(read, init, list, id, &mut sheet))
        .collect::<Result<Vec<_>, _>>()?;
    let [planet, first, second, third, fourth, english, japanese] = placements.as_slice() else {
        return Err(read.refused(Why::Layout));
    };
    let engine = ColourEffectRef(1);
    let bright = ColourEffectRef(2);
    let dim = ColourEffectRef(3);
    let (light, navigation) = navigation_light(rom)?;
    let read_effect = |record, definition, count, width, end| {
        effect(read.record(record), definition, count, width, end)
    };
    let effects = EffectContent::from([
        (
            engine,
            read_effect("Zebes engine accent", 0xe1a8, 2, 1, EffectEnd::StartsOver)?,
        ),
        (
            bright,
            read_effect("Zebes caption brightening", 0xe1b0, 8, 3, EffectEnd::Ends)?,
        ),
        (
            dim,
            read_effect("Zebes caption dimming", 0xe1b4, 8, 3, EffectEnd::Ends)?,
        ),
        (light, navigation),
    ]);
    let caption_hold = |at| hold(read.record("Zebes caption holds"), Place::new(SCENE, at));
    let scene = ZebesScene {
        pages: DrawingPages {
            flat: PageRefs {
                map: TileMapRef(1),
                graphics: TileGraphicsRef(1),
            },
            ship: PageRefs {
                map: TileMapRef(2),
                graphics: TileGraphicsRef(2),
            },
            ship_origin: PixelPoint {
                x: read.operand(Place::new(SCENE, 0xc74a), 0xa9)?.cast_signed(),
                y: read.operand(Place::new(SCENE, 0xc752), 0xa9)?.cast_signed(),
            },
            sprite_graphics: SpriteGraphicsRef(1),
        },
        planet: PlanetPictures {
            planet: planet.0,
            star_fields: enum_map::enum_map! {
                StarField::First => first.0,
                StarField::Second => second.0,
                StarField::Third => third.0,
                StarField::Fourth => fourth.0,
            },
            last_field: StarField::Fourth,
        },
        caption: CaptionContent {
            english: english.0,
            japanese: Some(japanese.0),
            holds: CaptionHolds {
                hidden_lead: caption_hold(0xccbb)?,
                english_lead: caption_hold(0xccc1)?,
                full_caption: caption_hold(0xccc7)?,
                fading_caption: caption_hold(0xcccd)?,
            },
            brightening: bright,
            dimming: dim,
        },
        engine_accent: engine,
    };
    let ship_map = graphics(read.record("Zebes ship map"), 0x96, 0xfe69, 0x600)?
        .into_iter()
        .skip(0x300)
        .collect();
    let ship_tiles = graphics(read.record("Zebes ship tiles"), 0x95, 0xa82f, 0x4000)?;
    let flat_map = words(&graphics(read.record("Zebes map"), 0x97, 0x8adb, 0x800)?);
    let zebes_tiles = words(&graphics(read.record("Zebes tiles"), 0x96, 0xec76, 0x4000)?);
    Ok(Zebes {
        scene,
        ship_map,
        ship_tiles,
        flat_map,
        zebes_tiles,
        pictures: placements
            .into_iter()
            .map(|(placement, map)| (placement.picture, map))
            .collect(),
        effects,
        navigation_light: light,
    })
}

/// The station's navigation light and the reference both cinematics name it by: the station
/// starts it, and the flight carries it running until its own setup replaces it.
///
/// # Errors
/// Fails if the original's effect cannot supply the light's samples.
pub fn navigation_light(rom: Lorom<'_>) -> Result<(ColourEffectRef, ColourEffect), Refused> {
    Ok((
        ColourEffectRef(4),
        effect(
            Reader::new(rom, "station navigation light"),
            0xe1b8,
            14,
            2,
            EffectEnd::StartsOver,
        )?,
    ))
}

fn picture(
    read: Reader<'_>,
    init: u16,
    list: u16,
    id: u16,
    sheet: &mut SheetBuilder<'_>,
) -> Result<(PlacedPicture, Spritemap), Refused> {
    let record = format!("Zebes drawing {id}");
    let read = read.record(&record);
    let operand = |offset| read.operand(Place::new(SCENE, offset), 0xa9);
    let anchor = PixelPoint {
        x: operand(init)?.cast_signed(),
        y: operand(init.wrapping_add(6))?.cast_signed(),
    };
    let palette = operand(init.wrapping_add(12))?;
    if palette & !0x0e00 != 0 {
        return Err(read.refused(Why::Layout));
    }
    let address = Place::new(0x8c, read.word(Place::new(SCENE, list))?);
    let sprite = sheet.drawing(address, read.name())?;
    let drawing = sheet
        .get(sprite)
        .ok_or_else(|| read.refused(Why::Unknown))?;
    if drawing.entries.len() >= 128 {
        return Err(read.refused(Why::Layout));
    }
    Ok((
        PlacedPicture {
            picture: SpritePictureRef(id),
            palette: PaletteRef(palette >> 9),
            anchor,
        },
        drawing.clone(),
    ))
}

/// Read one palette effect's list: the colour-index instruction, an optional go-to into a
/// shared run of samples, `count` samples of `width` colours, then a go-to back to the first
/// sample (`StartsOver`) or the delete instruction (`Ends`).
fn effect(
    read: Reader<'_>,
    definition: u16,
    count: usize,
    width: usize,
    end: EffectEnd,
) -> Result<ColourEffect, Refused> {
    let list = read.word(Place::new(PALETTES, definition.wrapping_add(2)))?;
    let at = Place::new(PALETTES, list);
    let first_word = read.word(read.advance(at, 2)?)?;
    let first_colour = u8::try_from(first_word / 2).map_err(|_| read.refused(Why::Layout))?;
    if read.word(at)? != 0xc655 || first_word % 2 != 0 {
        return Err(read.refused(Why::Layout));
    }
    let mut start = list.wrapping_add(4);
    let mut cursor = read.advance(at, 4)?;
    if read.word(cursor)? == 0xc61e {
        start = read.word(read.advance(cursor, 2)?)?;
        cursor = Place::new(PALETTES, start);
    }
    let mut samples = Vec::with_capacity(count);
    for _ in 0..count {
        let duration = hold(read, cursor)?;
        let bytes = read.bytes(read.advance(cursor, 2)?, width.saturating_mul(2))?;
        let colours = words(bytes)
            .into_iter()
            .map(|bits| Colour::new(bits).ok_or_else(|| read.refused(Why::Layout)))
            .collect::<Result<Vec<_>, _>>()?;
        cursor = read.advance(cursor, bytes.len().saturating_add(2))?;
        if read.word(cursor)? != 0xc595 {
            return Err(read.refused(Why::Layout));
        }
        samples.push(ColourSample::new(duration, colours).map_err(|_| read.refused(Why::Range))?);
        cursor = read.advance(cursor, 2)?;
    }
    let ending = match end {
        EffectEnd::StartsOver => {
            read.word(cursor)? == 0xc61e && read.word(read.advance(cursor, 2)?)? == start
        }
        EffectEnd::Ends => read.word(cursor)? == 0xc5cf,
    };
    if !ending {
        return Err(read.refused(Why::Layout));
    }
    ColourEffect::new(first_colour, samples, end).map_err(|_| read.refused(Why::Range))
}

fn graphics(read: Reader<'_>, bank: u8, offset: u16, size: usize) -> Result<Vec<u8>, Refused> {
    let bytes = read.decompressed(Place::new(bank, offset))?;
    bytes
        .get(..size)
        .map(<[u8]>::to_vec)
        .ok_or_else(|| read.refused(Why::Layout))
}

fn words(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .collect()
}

fn hold(read: Reader<'_>, at: Place) -> Result<NonZeroU16, Refused> {
    NonZeroU16::new(read.word(at)?).ok_or_else(|| read.refused(Why::Range))
}
