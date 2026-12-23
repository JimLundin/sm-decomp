use crate::exact::vram_map::{VideoLayout, ZebesTarget, place};
use crate::state::video::{
    BgMode, ColourMath, ColourMathLayers, ColourMathSelect, ColourWrite, DisplaySettings as Setini,
    Layer, Layers, Mode7Select, Mosaic, ObjectSelect, Registers, Scroll, TileBases, TilemapBase,
    Video, Windows,
};
use render::light::ScreenLight;
use rooms::landing_load::{
    BackgroundMode, Bg3Placement, ColourBlending, Display, DisplaySettings, LandingView,
    Layer as ModelLayer, Mosaic as ModelMosaic, MosaicSize, ObjectSizes, Scanning, TileSize,
    WindowMask,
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
            video.batch.registers.scroll[0] = Scroll {
                x: pixels.x.0.wrapping_add_signed(shake.x),
                y: pixels.y.0.wrapping_add_signed(shake.y),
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
const OBJECT_SIZE_AT: u32 = 5;
const OBJECT_BASES: u8 = 0x1F;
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

const fn register_layer(layer: ModelLayer) -> Layer {
    match layer {
        ModelLayer::Bg1 => Layer::Bg1,
        ModelLayer::Bg2 => Layer::Bg2,
        ModelLayer::Bg3 => Layer::Bg3,
        ModelLayer::Objects => Layer::Objects,
    }
}

fn layers(set: Set<ModelLayer>) -> Layers {
    set.members().map(register_layer).collect()
}

#[must_use]
pub fn write(registers: &mut Registers, settings: &DisplaySettings) -> Option<()> {
    let size = OBJECT_SIZES
        .iter()
        .position(|&sizes| sizes == settings.object_sizes)
        .and_then(|size| u8::try_from(size).ok())?;
    if settings.mode.0 > MODE_BITS
        || settings.windows == WindowMask::Applied
        || settings.blending == ColourBlending::On
        || settings.mosaic.layers.contains(ModelLayer::Objects)
    {
        return None;
    }
    let mosaic = settings.mosaic.size.get().wrapping_shl(MOSAIC_SIZE_AT)
        | u8::try_from(layers(settings.mosaic.layers).bits).ok()?;
    *registers = Registers {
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
    super::light::write(registers, settings.brightness);
    registers.set_gameplay_tile_layout();
    registers.objects =
        ObjectSelect((registers.objects.0 & OBJECT_BASES) | size.wrapping_shl(OBJECT_SIZE_AT));
    Some(())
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
                ModelLayer::Bg1,
                ModelLayer::Bg2,
                ModelLayer::Bg3,
                ModelLayer::Objects,
            ]),
            secondary: set_of([]),
            windows: WindowMask::Clear,
            blending: ColourBlending::Off,
            scanning: Scanning::Noninterlaced,
            mosaic: ModelMosaic {
                size: MosaicSize::NONE,
                layers: set_of([]),
            },
        },
    }
}

pub(crate) fn write_flight(registers: &mut Registers, report: &FlightReport) {
    let (mode, tilemap, tiles) = match report.view {
        FlightView::GunshipPlane => (BgMode::AFFINE, TilemapBase(0), TileBases(0)),
        FlightView::StationTiles => (BgMode(1), TilemapBase(0x5c), TileBases(6)),
    };
    registers.mode = mode;
    registers.mode7.select = match report.view.plane_overflow() {
        PlaneOverflow::Transparent => Mode7Select(0x80),
        PlaneOverflow::Cleared => Mode7Select(0),
    };
    if let Some(bg1) = registers.tilemaps.first_mut() {
        *bg1 = tilemap;
    }
    if let Some(bg12) = registers.tile_bases.first_mut() {
        *bg12 = tiles;
    }
    registers.main_screen = [Layer::Bg1, Layer::Objects].into_iter().collect();
    super::light::write(registers, report.brightness);
    super::plane::write(registers, report.plane, report.origin);
}

pub(crate) fn open_zebes(video: &mut crate::state::video::Video, view: ZebesView) {
    select_zebes(&mut video.committed, view);
    select_zebes(&mut video.batch.registers, view);
}

pub(crate) fn setup_flight(video: &mut crate::state::video::Video) {
    setup_zebes(&mut video.batch.registers, &mut video.batch.fixed_colour);
    video.committed.mode7 = video.batch.registers.mode7;
}

struct ZebesBackground {
    mode: BgMode,
    tilemap: TilemapBase,
    tiles: TileBases,
    overflow: Mode7Select,
}

pub(crate) fn select_zebes(registers: &mut Registers, view: ZebesView) {
    let background = match view {
        ZebesView::MosaicPage => {
            let [map, _] = place(VideoLayout::Zebes(ZebesTarget::FlatMap))
                .0
                .to_be_bytes();
            let [tiles, _] = (place(VideoLayout::Zebes(ZebesTarget::Tiles)).0 >> 12).to_le_bytes();
            ZebesBackground {
                mode: BgMode(1),
                tilemap: TilemapBase(map),
                tiles: TileBases(tiles),
                overflow: Mode7Select(0),
            }
        }
        ZebesView::ShipAndSprites | ZebesView::SpritesOnly => ZebesBackground {
            mode: BgMode::AFFINE,
            tilemap: TilemapBase(0),
            tiles: TileBases(0),
            overflow: Mode7Select(0x80),
        },
    };
    registers.mode = background.mode;
    registers.mode7.select = background.overflow;
    registers.tilemaps = [
        background.tilemap,
        TilemapBase(0),
        TilemapBase(0),
        TilemapBase(0),
    ];
    registers.tile_bases = [background.tiles, TileBases(0)];
    registers.main_screen = if view == ZebesView::SpritesOnly {
        Layers::from_iter([Layer::Objects])
    } else {
        Layers::from_iter([Layer::Bg1, Layer::Objects])
    };
    registers.sub_screen = Layers::default();
}

pub(crate) fn blackout_sprites_only(video: &mut Video) {
    let registers = &mut video.batch.registers;
    registers.mode = BgMode(1 | BG3_FRONT);
    registers.main_screen = Layers::default();
    registers.main_screen.insert(Layer::Objects);
    registers.sub_screen = Layers::default();
    registers.main_window_mask = Layers::default();
    registers.sub_window_mask = Layers::default();
    registers.colour_math.layers = ColourMathLayers::default();
    registers.colour_math.select = ColourMathSelect::default();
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
    registers.windows = Windows::default();
    registers.colour_math = ColourMath::default();
    registers.sub_window_mask = Layers::default();
    *fixed_colour = [ColourWrite(0x20), ColourWrite(0x40), ColourWrite(0x80)];
}

#[cfg(test)]
mod tests;
