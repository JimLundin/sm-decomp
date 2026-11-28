//! The Landing Site load's values as the console holds them.
//!
//! The landed view's settings become PPU registers, a prepared map's cells tilemap words, the
//! explored map's cells their bitmap words and the uploads' named pages VRAM word bases.
//!
//! Each conversion is the platform's layout, not a decision of the load. A value the console's
//! layout can't hold, or a register byte the model's types can't name, is `None`.

use data::map::MapCells;
use types::Colour;
use types::brightness::{Blanking, Brightness as Shown, Level};
use types::landing_load::{
    BackgroundMode, Bg3Placement, Bytes, CellPriority, ColourRow, DisplaySettings,
    Layer as ModelLayer, MapCell, MapSquare, Mosaic as ModelMosaic, MosaicSize, ObjectSizes,
    Scanning, TileSize, UploadDestination, Use,
};
use types::{Picture, Set};

use crate::state::video::{
    BgMode, Brightness, ColourMath, ColourWrite, DisplaySettings as Setini, FixedColour, Layer,
    Layers, Mosaic, ObjectSelect, Registers, VramWord, Windows,
};

/// The gameplay layout's page of the HUD graphics.
const HUD_PAGE: VramWord = VramWord(0x4000);
/// The gameplay layout's page of the sprite graphics.
const SPRITE_PAGE: VramWord = VramWord(0x6000);

/// The VRAM word an upload's destination starts at.
#[must_use]
pub const fn page(destination: UploadDestination) -> VramWord {
    match destination {
        UploadDestination::HudPage => HUD_PAGE,
        UploadDestination::SpritePage => SPRITE_PAGE,
    }
}

/// The bytes a run of `words` VRAM words uploads.
#[must_use]
pub fn word_bytes(words: usize) -> Option<Bytes> {
    u32::try_from(words)
        .ok()
        .and_then(|words| words.checked_mul(2))
        .map(Bytes)
}

/// BGMODE's mode bits.
const MODE_BITS: u8 = 0x07;
/// BGMODE's BG3 priority bit.
const BG3_FRONT: u8 = 0x08;
/// BGMODE's four tile size bits, one a background.
const TILE_SIZES: u8 = 0xF0;
/// INIDISP's brightness bits.
const BRIGHTNESS_BITS: u8 = 0x0F;
/// OBSEL's size selection starts at this bit.
const OBJECT_SIZE_AT: u32 = 5;
/// OBSEL's bits below the size selection: the object tile bases.
const OBJECT_BASES: u8 = 0x1F;
/// MOSAIC's block size starts at this bit.
const MOSAIC_SIZE_AT: u32 = 4;
/// MOSAIC's layer bits.
const MOSAIC_LAYERS: u8 = 0x0F;
/// SETINI's interlace bit.
const INTERLACE: u8 = 0x01;

/// OBSEL's size selections, by their number: the small and large object sides in px.
const OBJECT_SIZES: [(u8, u8); 6] = [(8, 16), (8, 32), (8, 64), (16, 32), (16, 64), (32, 64)];

/// The model's layers as the PPU's, in the bit order of TM, TS and MOSAIC.
const LAYERS: [(ModelLayer, Layer); 4] = [
    (ModelLayer::Bg1, Layer::Bg1),
    (ModelLayer::Bg2, Layer::Bg2),
    (ModelLayer::Bg3, Layer::Bg3),
    (ModelLayer::Objects, Layer::Objects),
];

fn layers(set: Set<ModelLayer>) -> Layers {
    let mut layers = Layers::default();
    for (model, ppu) in LAYERS {
        if set[model] {
            layers.insert(ppu);
        }
    }
    layers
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

/// Write `settings` to `registers`, with the gameplay layout's tile and map bases. The fixed
/// colour, scroll and mode 7 registers keep what they held.
#[must_use]
pub fn encode_display(registers: &mut Registers, settings: &DisplaySettings) -> Option<()> {
    let ObjectSizes { small, large } = settings.object_sizes;
    let size = OBJECT_SIZES
        .iter()
        .position(|&sizes| sizes == (small, large))
        .and_then(|size| u8::try_from(size).ok())?;
    if settings.mode.0 > MODE_BITS
        || settings.windows == Use::On
        || settings.blending == Use::On
        || settings.mosaic.layers[ModelLayer::Objects]
    {
        return None;
    }
    let mut mosaic_layers = settings.mosaic.layers;
    mosaic_layers[ModelLayer::Objects] = false;
    let mosaic = settings.mosaic.size.get().wrapping_shl(MOSAIC_SIZE_AT)
        | u8::try_from(layers(mosaic_layers).bits).ok()?;
    *registers = Registers {
        forced_blank: settings.brightness.blanking == Blanking::Blanked,
        brightness: Brightness(settings.brightness.level.get()),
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

/// The settings `registers` hold, if the model's types name them.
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
    let off = |on: bool| if on { Use::On } else { Use::Off };
    Some(DisplaySettings {
        brightness: Shown {
            level: Level::new(registers.brightness.0 & BRIGHTNESS_BITS)?,
            blanking: if registers.forced_blank {
                Blanking::Blanked
            } else {
                Blanking::Shown
            },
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
        windows: off(registers.windows != Windows::default()
            || !registers.main_window_mask.is_empty()
            || !registers.sub_window_mask.is_empty()),
        blending: off(registers.colour_math
            != ColourMath {
                fixed: registers.colour_math.fixed,
                ..ColourMath::default()
            }),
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

/// The fixed colour as the model's colour.
#[must_use]
pub fn colour(fixed: FixedColour) -> Colour {
    Colour::from_channels([fixed.red, fixed.green, fixed.blue].map(u16::from))
}

/// The model's colour as the fixed colour.
#[must_use]
pub fn fixed(colour: Colour) -> FixedColour {
    let [red, green, blue] = colour.channels().map(|channel| channel.to_le_bytes()[0]);
    FixedColour { red, green, blue }
}

/// COLDATA writes that set some components of the fixed colour and not others: the colour they
/// leave depends on the one before, which the model's queued colour can't state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartialWrite;

/// The colour the next publication's COLDATA writes set over `base`: none when they select no
/// component. Together they must select all three or none, so the result doesn't depend on `base`.
///
/// # Errors
/// [`PartialWrite`] when they select some components but not all three.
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

/// COLDATA's intensity bits; the bits above them select red, green and blue.
const INTENSITY: u8 = 0x1F;
/// COLDATA's three component selects together.
const ALL_COMPONENTS: u8 = !INTENSITY;

/// A tilemap word's tile number.
const TILE: u16 = 0x03FF;
/// A tilemap word's colour row starts at this bit.
const ROW_AT: u32 = 10;
/// A tilemap word's colour row bits, once shifted down.
const ROW: u16 = 0x07;
/// A tilemap word's priority bit.
const PRIORITY: u16 = 0x2000;
/// A tilemap word's flip bits.
const FLIPS: u16 = 0xC000;

/// A prepared map's cell as its tilemap word, unflipped.
#[must_use]
pub fn cell_word(cell: MapCell) -> u16 {
    u16::from(cell.tile)
        | u16::from(cell.row.get()).wrapping_shl(ROW_AT)
        | match cell.priority {
            CellPriority::Front => PRIORITY,
            CellPriority::Behind => 0,
        }
}

/// The cell a tilemap word holds; none when it is flipped, which a prepared cell can't be.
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

/// The explored cells as squares numbered along their rows.
#[must_use]
pub fn squares(cells: &MapCells) -> std::collections::BTreeSet<MapSquare> {
    let mut squares = std::collections::BTreeSet::new();
    for (row, &word) in (0_u32..).zip(&cells.0) {
        for column in (0..u64::BITS).filter(|&column| word.wrapping_shr(column) & 1 != 0) {
            let square = row.wrapping_mul(u64::BITS).wrapping_add(column);
            if let Ok(square) = u16::try_from(square) {
                squares.insert(MapSquare(square));
            }
        }
    }
    squares
}

/// The explored cells of these squares; none for a square past the map.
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
mod tests {
    use super::*;

    #[test]
    fn a_prepared_cell_round_trips_through_its_word() {
        for word in [0x2c0f, 0x006f, 0x0000, 0x0338, 0x002f] {
            assert_eq!(word_cell(word).map(cell_word), Some(word));
        }
        assert_eq!(word_cell(0x4000), None);
    }

    #[test]
    fn explored_cells_round_trip_through_squares() {
        let mut explored = MapCells::default();
        explored.0[0] = 1;
        explored.0[3] = 1 << 63 | 1 << 5;
        assert_eq!(cells(&squares(&explored)), Some(explored));
    }

    #[test]
    fn queued_writes_set_every_component_or_none() {
        let writes = [ColourWrite(0x25), ColourWrite(0x4c), ColourWrite(0x91)];
        let grey = FixedColour {
            red: 2,
            green: 3,
            blue: 4,
        };
        let over_black = queued(FixedColour::default(), writes);
        assert_eq!(over_black, queued(grey, writes));
        assert_eq!(
            over_black,
            Ok(Some(colour(FixedColour {
                red: 5,
                green: 12,
                blue: 17
            })))
        );
        assert_eq!(queued(grey, [ColourWrite(0); 3]), Ok(None));
        let red_only = [ColourWrite(0x25), ColourWrite(0), ColourWrite(0)];
        assert_eq!(queued(grey, red_only), Err(PartialWrite));
    }

    #[test]
    fn the_flight_display_round_trips() {
        let mut registers = Registers {
            forced_blank: true,
            objects: ObjectSelect(3),
            mode: BgMode(7),
            mosaic: Mosaic(1),
            ..Registers::default()
        };
        registers.main_screen.insert(Layer::Objects);
        let settings = decode_display(&registers).unwrap();
        let mut encoded = registers;
        encode_display(&mut encoded, &settings).unwrap();
        assert_eq!(decode_display(&encoded), Some(settings));
    }
}
