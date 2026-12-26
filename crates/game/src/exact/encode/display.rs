use core::num::Wrapping;

use crate::exact::vram_map::{VideoLayout, ZebesTarget, place};
use crate::state::video::{
    self, BgMode, ColourMath, ColourMathLayers, ColourMathSelect, ColourWrite, Layer, Layers,
    Mode7, Mode7Select, Mosaic, Registers, Scroll, TileBases, TilemapBase, Video, VramWord,
    Windows,
};
use render::light::ScreenLight;
use rooms::landing_load::{
    self, BackgroundMode, Bg3Placement, ColourBlending, Display, DisplaySettings, LandingView,
    MosaicSize, ObjectSizes, Scanning, TileSize, WindowMask,
};
use scenes::flight::{FlightReport, FlightView, PlaneOverflow};
use scenes::zebes::{ZebesPublication, ZebesView};
use types::{Pair, Px, Set, set_of};

#[derive(Clone, Copy, Debug)]
pub enum RoomDisplay {
    Encode,
    Discard,
}

impl RoomDisplay {
    pub(crate) fn stage(self, write: impl FnOnce()) {
        if matches!(self, Self::Encode) {
            write();
        }
    }

    pub(crate) fn receive<T, E>(
        self,
        skipped: T,
        write: impl FnOnce() -> Result<T, E>,
    ) -> Result<T, E> {
        match self {
            Self::Encode => write(),
            Self::Discard => Ok(skipped),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum FrontScrollSink {
    Encode,
    Discard,
}

impl FrontScrollSink {
    pub(crate) const fn prepare(self, video: &mut Video, pixels: Pair<Px>, shake: Pair<i16>) {
        if matches!(self, Self::Encode) {
            let Pair {
                x: Wrapping(horizontal),
                y: Wrapping(vertical),
            } = pixels;
            video.batch.registers.scroll[0] = Scroll {
                x: horizontal.wrapping_add_signed(shake.x),
                y: vertical.wrapping_add_signed(shake.y),
            };
        }
    }
}

pub(crate) const fn prepare_back_scroll(video: &mut Video, pixels: Pair<Px>) {
    video.batch.registers.scroll[1] = Scroll::from_pixels(pixels);
}

const MODE_BITS: u8 = 0x07;
const BG3_FRONT: u8 = 0x08;
const TILE_SIZES: u8 = 0xF0;
const STATION_TILEMAP: TilemapBase = TilemapBase(0x5c);
const STATION_TILE_BASES: TileBases = TileBases(6);
const MOSAIC_SIZE_AT: u32 = 4;
const INTERLACE: u8 = 0x01;

const OBJECT_SIZES: [ObjectSizes; 6] = [
    ObjectSizes {
        small: 8,
        large: 16,
    },
    ObjectSizes {
        small: 8,
        large: 32,
    },
    ObjectSizes {
        small: 8,
        large: 64,
    },
    ObjectSizes {
        small: 16,
        large: 32,
    },
    ObjectSizes {
        small: 16,
        large: 64,
    },
    ObjectSizes {
        small: 32,
        large: 64,
    },
];

const fn register_layer(layer: landing_load::Layer) -> Layer {
    match layer {
        landing_load::Layer::Bg1 => Layer::Bg1,
        landing_load::Layer::Bg2 => Layer::Bg2,
        landing_load::Layer::Bg3 => Layer::Bg3,
        landing_load::Layer::Objects => Layer::Objects,
    }
}

fn layers(set: Set<landing_load::Layer>) -> Layers {
    set.members().map(register_layer).collect()
}

#[must_use]
pub fn write(registers: &mut Registers, settings: &DisplaySettings) -> Option<()> {
    let prepared = prepared_registers(registers, settings)?;
    *registers = prepared;
    Some(())
}

fn prepared_registers(registers: &Registers, settings: &DisplaySettings) -> Option<Registers> {
    let size = OBJECT_SIZES
        .iter()
        .position(|&sizes| sizes == settings.object_sizes)
        .and_then(|size| u8::try_from(size).ok())?;
    let BackgroundMode(mode) = settings.mode;
    if mode > MODE_BITS
        || settings.windows == WindowMask::Applied
        || settings.blending == ColourBlending::On
        || settings
            .mosaic
            .layers
            .contains(landing_load::Layer::Objects)
    {
        return None;
    }
    let mosaic = settings.mosaic.size.get().wrapping_shl(MOSAIC_SIZE_AT)
        | u8::try_from(layers(settings.mosaic.layers).bits).ok()?;
    let mut prepared = Registers {
        mode: display_mode(mode, settings.bg3, settings.tiles),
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
        settings: video::DisplaySettings(match settings.scanning {
            Scanning::Interlaced => INTERLACE,
            Scanning::Noninterlaced => 0,
        }),
        ..registers.gameplay_tile_layout(size)
    };
    super::light::write(&mut prepared, settings.brightness);
    Some(prepared)
}

const fn display_mode(mode: u8, bg3: Bg3Placement, tiles: TileSize) -> BgMode {
    let foreground = match bg3 {
        Bg3Placement::Front => BG3_FRONT,
        Bg3Placement::Usual => 0,
    };
    let tile_sizes = match tiles {
        TileSize::Large => TILE_SIZES,
        TileSize::Small => 0,
    };
    BgMode(mode | foreground | tile_sizes)
}

pub(crate) fn write_landing(
    live: &mut Registers,
    next: &mut Registers,
    view: LandingView,
) -> Option<Display> {
    let settings = landing(view);
    write(live, &settings)?;
    write(next, &settings)?;
    Some(Display {
        live: settings,
        next: settings,
    })
}

pub(crate) fn landing(view: LandingView) -> DisplaySettings {
    match view {
        LandingView::Loading => DisplaySettings {
            brightness: ScreenLight::BLACK,
            mode: BackgroundMode(1),
            bg3: Bg3Placement::Front,
            tiles: TileSize::Small,
            object_sizes: ObjectSizes {
                small: 8,
                large: 16,
            },
            primary: set_of([
                landing_load::Layer::Bg1,
                landing_load::Layer::Bg2,
                landing_load::Layer::Bg3,
                landing_load::Layer::Objects,
            ]),
            secondary: set_of([]),
            windows: WindowMask::Clear,
            blending: ColourBlending::Off,
            scanning: Scanning::Noninterlaced,
            mosaic: landing_load::Mosaic {
                size: MosaicSize::NONE,
                layers: set_of([]),
            },
        },
    }
}

pub(crate) fn write_flight(registers: &mut Registers, report: &FlightReport) {
    let overflow = match report.view.plane_overflow() {
        PlaneOverflow::Transparent => Mode7Select(0x80),
        PlaneOverflow::Cleared => Mode7Select(0),
    };
    let background = match report.view {
        FlightView::GunshipPlane => BackgroundRegisters {
            mode: BgMode::AFFINE,
            tilemap: TilemapBase(0),
            tiles: TileBases(0),
            overflow,
        },
        FlightView::StationTiles => BackgroundRegisters {
            mode: BgMode(1),
            tilemap: STATION_TILEMAP,
            tiles: STATION_TILE_BASES,
            overflow,
        },
    };
    let previous = *registers;
    let [_, second, third, fourth] = previous.tilemaps;
    let [_, back_bases] = previous.tile_bases;
    *registers = Registers {
        tilemaps: [background.tilemap, second, third, fourth],
        tile_bases: [background.tiles, back_bases],
        main_screen: Layers::from_iter([Layer::Bg1, Layer::Objects]),
        mode: background.mode,
        mode7: background.mode7(previous.mode7),
        ..previous
    };
    super::light::write(registers, report.brightness);
    super::plane::write(registers, report.plane, report.origin);
}

pub(crate) fn open_zebes(video: &mut crate::state::video::Video, view: ZebesView) {
    let display = ZebesDisplay::for_view(view);
    display.write(&mut video.committed);
    display.write(&mut video.batch.registers);
}

pub(crate) fn setup_flight(video: &mut crate::state::video::Video) {
    setup_zebes(&mut video.batch.registers, &mut video.batch.fixed_colour);
    video.committed.mode7 = video.batch.registers.mode7;
}

struct BackgroundRegisters {
    mode: BgMode,
    tilemap: TilemapBase,
    tiles: TileBases,
    overflow: Mode7Select,
}

impl BackgroundRegisters {
    const fn mode7(&self, previous: Mode7) -> Mode7 {
        let Mode7 { matrix, centre, .. } = previous;
        Mode7 {
            select: self.overflow,
            matrix,
            centre,
        }
    }
}

struct ZebesDisplay {
    background: BackgroundRegisters,
    main_screen: Layers,
}

impl ZebesDisplay {
    fn for_view(view: ZebesView) -> Self {
        const AFFINE: BackgroundRegisters = BackgroundRegisters {
            mode: BgMode::AFFINE,
            tilemap: TilemapBase(0),
            tiles: TileBases(0),
            overflow: Mode7Select(0x80),
        };
        let scenery = || Layers::from_iter([Layer::Bg1, Layer::Objects]);
        match view {
            ZebesView::MosaicPage => {
                let VramWord(map_address) = place(VideoLayout::Zebes(ZebesTarget::FlatMap));
                let [map, _] = map_address.to_be_bytes();
                let VramWord(tile_address) = place(VideoLayout::Zebes(ZebesTarget::Tiles));
                let [tiles, _] = (tile_address >> 12).to_le_bytes();
                let background = BackgroundRegisters {
                    mode: BgMode(1),
                    tilemap: TilemapBase(map),
                    tiles: TileBases(tiles),
                    overflow: Mode7Select(0),
                };
                Self {
                    background,
                    main_screen: scenery(),
                }
            }
            ZebesView::ShipAndSprites => Self {
                background: AFFINE,
                main_screen: scenery(),
            },
            ZebesView::SpritesOnly => Self {
                background: AFFINE,
                main_screen: Layers::from_iter([Layer::Objects]),
            },
        }
    }

    fn write(&self, registers: &mut Registers) {
        let background = &self.background;
        let previous = *registers;
        *registers = Registers {
            tilemaps: [
                background.tilemap,
                TilemapBase(0),
                TilemapBase(0),
                TilemapBase(0),
            ],
            tile_bases: [background.tiles, TileBases(0)],
            main_screen: self.main_screen,
            sub_screen: Layers::default(),
            mode: background.mode,
            mode7: background.mode7(previous.mode7),
            ..previous
        };
    }
}

pub(crate) fn select_zebes(registers: &mut Registers, view: ZebesView) {
    ZebesDisplay::for_view(view).write(registers);
}

pub(crate) fn blackout_sprites_only(video: &mut Video) {
    let previous = video.batch.registers;
    video.batch.registers = Registers {
        mode: BgMode(1 | BG3_FRONT),
        main_screen: Layers::from_iter([Layer::Objects]),
        sub_screen: Layers::default(),
        main_window_mask: Layers::default(),
        sub_window_mask: Layers::default(),
        colour_math: ColourMath {
            layers: ColourMathLayers::default(),
            select: ColourMathSelect::default(),
            ..previous.colour_math
        },
        ..previous
    };
}

pub(crate) fn write_zebes(registers: &mut Registers, picture: &ZebesPublication) {
    select_zebes(registers, picture.view);
    super::light::write(registers, picture.light);
    super::plane::write(
        registers,
        picture.plane,
        Pair {
            x: picture.origin.x,
            y: picture.origin.y,
        },
    );
    registers.mosaic = Mosaic(picture.mosaic.get().saturating_sub(1) << 4 | 1);
}

pub(crate) fn setup_zebes(registers: &mut Registers, fixed_colour: &mut [ColourWrite; 3]) {
    *registers = Registers {
        windows: Windows::default(),
        colour_math: ColourMath::default(),
        sub_window_mask: Layers::default(),
        ..*registers
    };
    *fixed_colour = ColourWrite::CLEAR;
}

#[cfg(test)]
mod tests;
