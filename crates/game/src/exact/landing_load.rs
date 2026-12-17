use crate::exact::vram_map::{LandingTarget, VideoLayout::LandingLoad, place};
use data::map::MapCells;
use render::Colour;
use render::light::{Level, ScreenLight};
use rooms::landing_load::{
    BackgroundMode, Bg3Placement, Bytes, CellPriority, ColourBlending, ColourRow, DisplaySettings,
    Layer as ModelLayer, MapCell, MapSquare, Mosaic as ModelMosaic, MosaicSize, ObjectSizes,
    Scanning, TileSize, UploadDestination, WindowMask,
};
use types::{Picture, Set};

use crate::state::video::{
    BgMode, Brightness, ColourMath, ColourWrite, DisplaySettings as Setini, FixedColour, Layer,
    Layers, Mosaic, ObjectSelect, Registers, VramWord, Windows,
};

#[must_use]
pub const fn page(destination: UploadDestination) -> VramWord {
    place(LandingLoad(match destination {
        UploadDestination::HudPage => LandingTarget::HudPage,
        UploadDestination::SpritePage => LandingTarget::SpritePage,
    }))
}

#[must_use]
pub fn word_bytes(words: usize) -> Option<Bytes> {
    u32::try_from(words)
        .ok()
        .and_then(|words| words.checked_mul(2))
        .map(Bytes)
}

const MODE_BITS: u8 = 0x07;
const BG3_FRONT: u8 = 0x08;
const TILE_SIZES: u8 = 0xF0;
const BRIGHTNESS_BITS: u8 = 0x0F;
const OBJECT_SIZE_AT: u32 = 5;
const OBJECT_BASES: u8 = 0x1F;
const MOSAIC_SIZE_AT: u32 = 4;
const MOSAIC_LAYERS: u8 = 0x0F;
const INTERLACE: u8 = 0x01;

const OBJECT_SIZES: [(u8, u8); 6] = [(8, 16), (8, 32), (8, 64), (16, 32), (16, 64), (32, 64)];

const LAYERS: [(ModelLayer, Layer); 4] = [
    (ModelLayer::Bg1, Layer::Bg1),
    (ModelLayer::Bg2, Layer::Bg2),
    (ModelLayer::Bg3, Layer::Bg3),
    (ModelLayer::Objects, Layer::Objects),
];

fn layers(set: Set<ModelLayer>) -> Layers {
    LAYERS
        .into_iter()
        .filter(|(model, _)| set[*model])
        .map(|(_, ppu)| ppu)
        .collect()
}

fn model_layers(layers: Layers) -> Option<Set<ModelLayer>> {
    if layers.contains(Layer::Bg4) {
        return None;
    }
    Some(
        LAYERS
            .into_iter()
            .map(|(model, ppu)| (model, layers.contains(ppu)))
            .collect(),
    )
}

#[must_use]
pub fn encode_display(registers: &mut Registers, settings: &DisplaySettings) -> Option<()> {
    let ObjectSizes { small, large } = settings.object_sizes;
    let size = OBJECT_SIZES
        .iter()
        .position(|&sizes| sizes == (small, large))
        .and_then(|size| u8::try_from(size).ok())?;
    if settings.mode.0 > MODE_BITS
        || settings.windows == WindowMask::Applied
        || settings.blending == ColourBlending::On
        || settings.mosaic.layers[ModelLayer::Objects]
    {
        return None;
    }
    let mut mosaic_layers = settings.mosaic.layers;
    mosaic_layers[ModelLayer::Objects] = false;
    let mosaic = settings.mosaic.size.get().wrapping_shl(MOSAIC_SIZE_AT)
        | u8::try_from(layers(mosaic_layers).bits).ok()?;
    *registers = Registers {
        forced_blank: matches!(settings.brightness, ScreenLight::Blank(_)).into(),
        brightness: Brightness(settings.brightness.level().get()),
        mode: BgMode(
            settings.mode.0
                | match settings.bg3 {
                    Bg3Placement::Front => BG3_FRONT,
                    Bg3Placement::Usual => 0,
                }
                | match settings.tiles {
                    TileSize::Large => TILE_SIZES,
                    TileSize::Small => 0,
                },
        ),
        mosaic: Mosaic(mosaic),
        windows: Windows::default(),
        main_screen: layers(settings.primary),
        sub_screen: layers(settings.secondary),
        main_window_mask: Layers::default(),
        sub_window_mask: Layers::default(),
        colour_math: ColourMath {
            fixed: registers.colour_math.fixed,
            ..ColourMath::default()
        },
        settings: Setini(match settings.scanning {
            Scanning::Interlaced => INTERLACE,
            Scanning::Noninterlaced => 0,
        }),
        ..*registers
    };
    registers.set_gameplay_tile_layout();
    registers.objects =
        ObjectSelect((registers.objects.0 & OBJECT_BASES) | size.wrapping_shl(OBJECT_SIZE_AT));
    Some(())
}

#[must_use]
pub fn decode_display(registers: &Registers) -> Option<DisplaySettings> {
    let (small, large) = *OBJECT_SIZES.get(usize::from(
        registers.objects.0.wrapping_shr(OBJECT_SIZE_AT),
    ))?;
    let tiles = match registers.mode.0 & TILE_SIZES {
        0 => TileSize::Small,
        TILE_SIZES => TileSize::Large,
        _ => return None,
    };
    let mosaic_layers = Layers {
        bits: u32::from(registers.mosaic.0 & MOSAIC_LAYERS),
        members: std::marker::PhantomData,
    };
    let level = Level::new(registers.brightness.0 & BRIGHTNESS_BITS)?;
    Some(DisplaySettings {
        brightness: if registers.is_forced_blank() {
            ScreenLight::Blank(level)
        } else {
            ScreenLight::Lit(level)
        },
        mode: BackgroundMode(registers.mode.0 & MODE_BITS),
        bg3: if registers.mode.0 & BG3_FRONT == 0 {
            Bg3Placement::Usual
        } else {
            Bg3Placement::Front
        },
        tiles,
        object_sizes: ObjectSizes { small, large },
        primary: model_layers(registers.main_screen)?,
        secondary: model_layers(registers.sub_screen)?,
        windows: (registers.windows != Windows::default()
            || !registers.main_window_mask.is_empty()
            || !registers.sub_window_mask.is_empty())
        .into(),
        blending: (registers.colour_math
            != ColourMath {
                fixed: registers.colour_math.fixed,
                ..ColourMath::default()
            })
        .into(),
        scanning: if registers.settings.0 & INTERLACE == 0 {
            Scanning::Noninterlaced
        } else {
            Scanning::Interlaced
        },
        mosaic: ModelMosaic {
            size: MosaicSize::new(registers.mosaic.0.wrapping_shr(MOSAIC_SIZE_AT))?,
            layers: model_layers(mosaic_layers)?,
        },
    })
}

#[must_use]
pub fn colour(fixed: FixedColour) -> Colour {
    Colour::from_channels([fixed.red, fixed.green, fixed.blue].map(u16::from))
}

#[must_use]
pub fn fixed(colour: Colour) -> FixedColour {
    let [red, green, blue] = colour.channels().map(|channel| channel.to_le_bytes()[0]);
    FixedColour { red, green, blue }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialWrite;

pub fn queued(base: FixedColour, writes: [ColourWrite; 3]) -> Result<Option<Colour>, PartialWrite> {
    let selects = writes
        .iter()
        .fold(0, |selects, write| selects | (write.0 & !INTENSITY));
    match selects {
        0 => Ok(None),
        ALL_COMPONENTS => Ok(Some(colour(
            writes.into_iter().fold(base, FixedColour::with),
        ))),
        _ => Err(PartialWrite),
    }
}

const INTENSITY: u8 = 0x1F;
const ALL_COMPONENTS: u8 = !INTENSITY;

const TILE: u16 = 0x03FF;
const ROW_AT: u32 = 10;
const ROW: u16 = 0x07;
const PRIORITY: u16 = 0x2000;
const FLIPS: u16 = 0xC000;

#[must_use]
pub fn cell_word(cell: MapCell) -> u16 {
    u16::from(cell.tile)
        | u16::from(cell.row.get()).wrapping_shl(ROW_AT)
        | match cell.priority {
            CellPriority::Front => PRIORITY,
            CellPriority::Behind => 0,
        }
}

#[must_use]
pub fn word_cell(word: u16) -> Option<MapCell> {
    if word & FLIPS != 0 {
        return None;
    }
    Some(MapCell {
        tile: Picture::new(word & TILE)?,
        row: ColourRow::new(u8::try_from(word.wrapping_shr(ROW_AT) & ROW).ok()?)?,
        priority: if word & PRIORITY == 0 {
            CellPriority::Behind
        } else {
            CellPriority::Front
        },
    })
}

#[must_use]
pub fn squares(cells: &MapCells) -> std::collections::BTreeSet<MapSquare> {
    let mut squares = std::collections::BTreeSet::new();
    for (row, &word) in (0_u32..).zip(&cells.0) {
        let start = row.wrapping_mul(u64::BITS);
        squares.extend(
            (0..u64::BITS)
                .filter(|&column| word.wrapping_shr(column) & 1 != 0)
                .filter_map(|column| u16::try_from(start.wrapping_add(column)).ok())
                .map(MapSquare),
        );
    }
    squares
}

#[must_use]
pub fn cells<'a>(squares: impl IntoIterator<Item = &'a MapSquare>) -> Option<MapCells> {
    let mut cells = MapCells::default();
    for square in squares {
        let index = u32::from(square.0);
        let word = cells
            .0
            .get_mut(usize::try_from(index.checked_div(u64::BITS)?).ok()?)?;
        *word |= 1_u64.wrapping_shl(index.checked_rem(u64::BITS)?);
    }
    Some(cells)
}

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoControl {
    Carried,
    Loading,
}

impl VideoControl {
    #[must_use]
    pub const fn auto_read(self) -> bool {
        matches!(self, Self::Loading)
    }
}
