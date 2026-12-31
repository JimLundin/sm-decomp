use std::num::NonZeroU16;

use crate::art::{Depth, cell};
use crate::frames::SheetBuilder;
use crate::reader::{Reader, Refused, RomAddress, Why};
use crate::rom::Lorom;
use data::assets::art::{AffineTileIndex, Cell};
use data::assets::zebes::{
    CaptionContent, CaptionHolds, Colour, ColourEffect, ColourEffectRef, DrawingPages,
    EffectContent, PageRefs, PaletteRef, PixelPoint, PlacedPicture, PlanetPictures,
    SpriteGraphicsRef, SpritePictureRef, StarField, TileGraphicsRef, TileMapRef, Zebes, ZebesScene,
};
use data::spritemap::Spritemap;
use types::program::{Frames, Program, Step, StepIndex, clip};

const SCENE: u8 = 0x8b;
const PALETTES: u8 = 0x8d;

struct GraphicsWindow {
    source: RomAddress,
    byte_count: usize,
}

impl GraphicsWindow {
    fn read(&self, read: Reader<'_>) -> Result<Vec<u8>, Refused> {
        let bytes = read.decompressed(self.source)?;
        let window = bytes
            .get(..self.byte_count)
            .ok_or_else(|| read.refused(Why::Layout))?;
        Ok(window.to_vec())
    }
}

const SHIP_MAP_WINDOW: GraphicsWindow = GraphicsWindow {
    source: RomAddress::new(0x96, 0xfe69),
    byte_count: 0x600,
};

const TILE_SHEET_WINDOW: GraphicsWindow = GraphicsWindow {
    source: RomAddress::new(0x96, 0xec76),
    byte_count: 0x4000,
};

const FLAT_MAP_WINDOW: GraphicsWindow = GraphicsWindow {
    source: RomAddress::new(0x97, 0x8adb),
    byte_count: 0x800,
};

#[derive(Clone, Copy)]
struct DrawingSource {
    picture: SpritePictureRef,
    initializer: u16,
    list: u16,
}

const DRAW_ORDER: [DrawingSource; 7] = [
    DrawingSource {
        picture: SpritePictureRef(1),
        initializer: 0xc83b,
        list: 0xccad,
    },
    DrawingSource {
        picture: SpritePictureRef(2),
        initializer: 0xc943,
        list: 0xcd85,
    },
    DrawingSource {
        picture: SpritePictureRef(3),
        initializer: 0xc957,
        list: 0xcd8d,
    },
    DrawingSource {
        picture: SpritePictureRef(4),
        initializer: 0xc96b,
        list: 0xcd95,
    },
    DrawingSource {
        picture: SpritePictureRef(5),
        initializer: 0xc97f,
        list: 0xcd9d,
    },
    DrawingSource {
        picture: SpritePictureRef(6),
        initializer: 0xc992,
        list: 0xccc3,
    },
    DrawingSource {
        picture: SpritePictureRef(7),
        initializer: 0xc9e6,
        list: 0xccd7,
    },
];

pub fn import(rom: Lorom<'_>) -> Result<Zebes, Refused> {
    let read = Reader::new(rom, "Zebes flight");
    let mut sheet = SheetBuilder::default();
    let placements = DRAW_ORDER
        .into_iter()
        .map(|source| picture(read, source, &mut sheet))
        .collect::<Result<Vec<DecodedDrawing>, Refused>>()?;
    let drawings: &[DecodedDrawing; 7] = placements
        .as_array()
        .ok_or_else(|| read.refused(Why::Layout))?;
    let light = navigation_light(rom)?;
    let navigation_light = light.reference;
    let effects = scene_effects(read, light)?;
    let scene = zebes_scene(read, drawings)?;
    let ship_map = SHIP_MAP_WINDOW
        .read(read.record("Zebes ship map"))?
        .into_iter()
        .skip(0x300)
        .map(AffineTileIndex)
        .collect();
    let flat_map = flat_map(read.record("Zebes map"))?;
    let tiles = read.record("Zebes tiles");
    let zebes_tiles = crate::art::sheet(&TILE_SHEET_WINDOW.read(tiles)?, Depth::Four)
        .ok_or_else(|| tiles.refused(Why::Layout))?;
    Ok(Zebes {
        scene,
        art: data::assets::zebes::Art {
            ship_map,
            flat_map,
            zebes_tiles,
            pictures: placements.into_iter().map(picture_binding).collect(),
            effects,
            navigation_light,
        },
    })
}

pub(crate) const ENGINE: ColourEffectRef = ColourEffectRef(1);
const BRIGHT: ColourEffectRef = ColourEffectRef(2);
const DIM: ColourEffectRef = ColourEffectRef(3);

fn scene_effects(read: Reader<'_>, light: EffectEntry) -> Result<EffectContent, Refused> {
    let read_effect =
        |record, definition, shape, end| effect(read.record(record), definition, shape, end);
    let accent = engine_accent(read.record("Zebes engine accent"), 0xe1a8)?;
    let brightening = read_effect(
        "Zebes caption brightening",
        0xe1b0,
        CAPTION_SHAPE,
        Ending::Ends,
    )?;
    let dimming = read_effect("Zebes caption dimming", 0xe1b4, CAPTION_SHAPE, Ending::Ends)?;
    Ok(effect_content(Vec::from([
        EffectEntry {
            reference: ENGINE,
            effect: accent,
        },
        EffectEntry {
            reference: BRIGHT,
            effect: brightening,
        },
        EffectEntry {
            reference: DIM,
            effect: dimming,
        },
        light,
    ])))
}

fn zebes_scene(read: Reader<'_>, drawings: &[DecodedDrawing; 7]) -> Result<ZebesScene, Refused> {
    let [planet, first, second, third, fourth, english, japanese] = drawings;
    Ok(ZebesScene {
        pages: drawing_pages(read)?,
        planet: PlanetPictures {
            planet: planet.placement,
            star_fields: enum_map::EnumMap::from_array([
                first.placement,
                second.placement,
                third.placement,
                fourth.placement,
            ]),
            last_field: StarField::Fourth,
        },
        caption: CaptionContent {
            english: english.placement,
            japanese: Some(japanese.placement),
            holds: caption_holds(read)?,
            brightening: BRIGHT,
            dimming: DIM,
        },
        engine_accent: ENGINE,
    })
}

fn drawing_pages(read: Reader<'_>) -> Result<DrawingPages, Refused> {
    Ok(DrawingPages {
        flat: PageRefs {
            map: TileMapRef(1),
            graphics: TileGraphicsRef(1),
        },
        ship: PageRefs {
            map: TileMapRef(2),
            graphics: TileGraphicsRef(2),
        },
        ship_origin: PixelPoint {
            x: read
                .operand(RomAddress::new(SCENE, 0xc74a), 0xa9)?
                .cast_signed(),
            y: read
                .operand(RomAddress::new(SCENE, 0xc752), 0xa9)?
                .cast_signed(),
        },
        sprite_graphics: SpriteGraphicsRef(1),
    })
}

fn caption_holds(read: Reader<'_>) -> Result<CaptionHolds, Refused> {
    let caption_hold = |at| {
        hold(
            read.record("Zebes caption holds"),
            RomAddress::new(SCENE, at),
        )
    };
    Ok(CaptionHolds {
        hidden_lead: caption_hold(0xccbb)?,
        english_lead: caption_hold(0xccc1)?,
        full_caption: caption_hold(0xccc7)?,
        fading_caption: caption_hold(0xcccd)?,
    })
}

pub struct EffectEntry {
    pub reference: ColourEffectRef,
    pub effect: ColourEffect,
}

pub fn effect_content(entries: Vec<EffectEntry>) -> EffectContent {
    entries
        .into_iter()
        .map(|entry| (entry.reference, entry.effect))
        .collect()
}

pub fn navigation_light(rom: Lorom<'_>) -> Result<EffectEntry, Refused> {
    Ok(EffectEntry {
        reference: ColourEffectRef(4),
        effect: light_program(Reader::new(rom, "station navigation light"), 0xe1b8)?,
    })
}

pub(crate) fn engine_accent(read: Reader<'_>, definition: u16) -> Result<ColourEffect, Refused> {
    effect(read, definition, ENGINE_SHAPE, Ending::StartsOver)
}

pub(crate) fn light_program(read: Reader<'_>, definition: u16) -> Result<ColourEffect, Refused> {
    effect(
        read,
        definition,
        EffectShape {
            rows: 14,
            colours_per_row: 2,
        },
        Ending::StartsOver,
    )
}

fn picture_binding(drawing: DecodedDrawing) -> data::assets::zebes::PictureBinding {
    data::assets::zebes::PictureBinding {
        picture: drawing.placement.picture,
        map: drawing.map,
    }
}

struct DecodedDrawing {
    placement: PlacedPicture,
    map: Spritemap,
}

fn picture(
    read: Reader<'_>,
    source: DrawingSource,
    sheet: &mut SheetBuilder,
) -> Result<DecodedDrawing, Refused> {
    let SpritePictureRef(id) = source.picture;
    let record = format!("Zebes drawing {id}");
    let record_reader = read.record(&record);
    let operand = |offset| record_reader.operand(RomAddress::new(SCENE, offset), 0xa9);
    let anchor = PixelPoint {
        x: operand(source.initializer)?.cast_signed(),
        y: operand(source.initializer.wrapping_add(6))?.cast_signed(),
    };
    let palette = operand(source.initializer.wrapping_add(12))?;
    if palette & !0x0e00 != 0 {
        Err(record_reader.refused(Why::Layout))
    } else {
        let address = RomAddress::new(
            0x8c,
            record_reader.word(RomAddress::new(SCENE, source.list))?,
        );
        let sprite = sheet.drawing(record_reader, address)?;
        let drawing = sheet
            .get(sprite)
            .ok_or_else(|| record_reader.refused(Why::Unknown))?;
        if drawing.entries.len() < 128 {
            Ok(DecodedDrawing {
                placement: PlacedPicture {
                    picture: source.picture,
                    palette: PaletteRef(palette >> 9),
                    anchor,
                },
                map: drawing.clone(),
            })
        } else {
            Err(record_reader.refused(Why::Layout))
        }
    }
}

struct EffectShape {
    rows: usize,
    colours_per_row: usize,
}

const ENGINE_SHAPE: EffectShape = EffectShape {
    rows: 2,
    colours_per_row: 1,
};
const CAPTION_SHAPE: EffectShape = EffectShape {
    rows: 8,
    colours_per_row: 3,
};

fn terminal_step(
    read: Reader<'_>,
    cursor: RomAddress,
    start: u16,
    end: Ending,
) -> Result<Step<clip::Clip<Vec<Colour>>>, Refused> {
    let terminal_word = read.word(cursor)?;
    match end {
        Ending::StartsOver => {
            if terminal_word == 0xc61e && read.word(read.advance(cursor, 2)?)? == start {
                Ok(Step::Goto(StepIndex(0)))
            } else {
                Err(read.refused(Why::Layout))
            }
        }
        Ending::Ends => {
            if terminal_word == 0xc5cf {
                Ok(Step::End)
            } else {
                Err(read.refused(Why::Layout))
            }
        }
    }
}

struct EffectRows {
    steps: Vec<Step<clip::Clip<Vec<Colour>>>>,
    cursor: RomAddress,
}

impl EffectRows {
    fn read_row(mut self, read: Reader<'_>, colours_per_row: usize) -> Result<Self, Refused> {
        let duration = Frames::new(read.word(self.cursor)?)
            .filter(|frames| frames.get() < 0x8000)
            .ok_or_else(|| read.refused(Why::Range))?;
        let colours = read
            .words(read.advance(self.cursor, 2)?, colours_per_row)?
            .into_iter()
            .map(|bits| Colour::new(bits).ok_or_else(|| read.refused(Why::Layout)))
            .collect::<Result<Vec<Colour>, Refused>>()?;
        let row_end = read.advance(
            self.cursor,
            colours_per_row.saturating_mul(2).saturating_add(2),
        )?;
        if read.word(row_end)? == 0xc595 {
            Ok(())
        } else {
            Err(read.refused(Why::Layout))
        }?;
        self.steps.push(clip::show(colours, duration));
        Ok(Self {
            cursor: read.advance(row_end, 2)?,
            ..self
        })
    }
}

#[derive(Clone, Copy)]
enum Ending {
    StartsOver,
    Ends,
}

fn effect(
    read: Reader<'_>,
    definition: u16,
    EffectShape {
        rows: row_count,
        colours_per_row,
    }: EffectShape,
    end: Ending,
) -> Result<ColourEffect, Refused> {
    let list = read.word(RomAddress::new(PALETTES, definition.wrapping_add(2)))?;
    let at = RomAddress::new(PALETTES, list);
    let first_word = read.word(read.advance(at, 2)?)?;
    let first_colour = u8::try_from(first_word / 2).map_err(|_| read.refused(Why::Layout))?;
    if read.word(at)? != 0xc655 || first_word % 2 != 0 {
        Err(read.refused(Why::Layout))
    } else {
        Ok(())
    }?;
    let header_end = read.advance(at, 4)?;
    let first_row = if read.word(header_end)? == 0xc61e {
        RomAddress::new(PALETTES, read.word(read.advance(header_end, 2)?)?)
    } else {
        header_end
    };
    let start = first_row.offset;
    let EffectRows { mut steps, cursor } = (0..row_count).try_fold(
        EffectRows {
            steps: Vec::with_capacity(row_count.saturating_add(1)),
            cursor: first_row,
        },
        |read_rows, _| read_rows.read_row(read, colours_per_row),
    )?;
    let terminal = terminal_step(read, cursor, start, end)?;
    steps.push(terminal);
    ColourEffect::new(first_colour, Program(steps)).map_err(|_| read.refused(Why::Range))
}

fn flat_map(read: Reader<'_>) -> Result<Vec<Cell>, Refused> {
    let bytes = FLAT_MAP_WINDOW.read(read)?;
    let words = crate::reader::complete_records(&bytes).ok_or_else(|| read.refused(Why::Layout))?;
    Ok(words
        .iter()
        .copied()
        .map(u16::from_le_bytes)
        .map(cell)
        .collect())
}

fn hold(read: Reader<'_>, at: RomAddress) -> Result<NonZeroU16, Refused> {
    NonZeroU16::new(read.word(at)?).ok_or_else(|| read.refused(Why::Range))
}

#[cfg(test)]
mod tests;
