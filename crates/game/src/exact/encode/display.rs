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
        .filter(|(model, _)| set.contains(*model))
        .map(|(_, ppu)| ppu)
        .collect()
}

#[must_use]
pub fn write(registers: &mut Registers, settings: &DisplaySettings) -> Option<()> {
    let ObjectSizes { small, large } = settings.object_sizes;
    let size = OBJECT_SIZES
        .iter()
        .position(|&sizes| sizes == (small, large))
        .and_then(|size| u8::try_from(size).ok())?;
    if settings.mode.0 > MODE_BITS
        || settings.windows == WindowMask::Applied
        || settings.blending == ColourBlending::On
        || settings.mosaic.layers.contains(ModelLayer::Objects)
    {
        return None;
    }
    let mut mosaic_layers = settings.mosaic.layers;
    mosaic_layers.remove(ModelLayer::Objects);
    let mosaic = settings.mosaic.size.get().wrapping_shl(MOSAIC_SIZE_AT)
        | u8::try_from(layers(mosaic_layers).bits).ok()?;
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

pub(crate) fn select_zebes(registers: &mut Registers, view: ZebesView) {
    let (mode, overflow, tilemap, tiles) = match view {
        ZebesView::MosaicPage => {
            let [map, _] = place(VideoLayout::Zebes(ZebesTarget::FlatMap))
                .0
                .to_be_bytes();
            let [tiles, _] = (place(VideoLayout::Zebes(ZebesTarget::Tiles)).0 >> 12).to_le_bytes();
            (
                BgMode(1),
                Mode7Select(0),
                TilemapBase(map),
                TileBases(tiles),
            )
        }
        ZebesView::ShipAndSprites | ZebesView::SpritesOnly => (
            BgMode::AFFINE,
            Mode7Select(0x80),
            TilemapBase(0),
            TileBases(0),
        ),
    };
    registers.mode = mode;
    registers.mode7.select = overflow;
    registers.tilemaps = [tilemap, TilemapBase(0), TilemapBase(0), TilemapBase(0)];
    registers.tile_bases = [tiles, TileBases(0)];
    let mut main = Layers::default();
    main.insert(Layer::Objects);
    if view != ZebesView::SpritesOnly {
        main.insert(Layer::Bg1);
    }
    registers.main_screen = main;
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
mod tests {
    use super::*;
    use crate::state::video::ForcedBlank;
    use render::light::Level;
    const BRIGHTNESS_BITS: u8 = 0x0F;
    const MOSAIC_LAYERS: u8 = 0x0F;

    fn model_layers(layers: Layers) -> Option<Set<ModelLayer>> {
        if layers.contains(Layer::Bg4) {
            return None;
        }
        Some(
            LAYERS
                .into_iter()
                .filter(|(_, ppu)| layers.contains(*ppu))
                .map(|(model, _)| model)
                .collect(),
        )
    }

    fn read(registers: &Registers) -> Option<DisplaySettings> {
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
            windows: if registers.windows != Windows::default()
                || !registers.main_window_mask.is_empty()
                || !registers.sub_window_mask.is_empty()
            {
                WindowMask::Applied
            } else {
                WindowMask::Clear
            },
            blending: if registers.colour_math
                == (ColourMath {
                    fixed: registers.colour_math.fixed,
                    ..ColourMath::default()
                }) {
                ColourBlending::Off
            } else {
                ColourBlending::On
            },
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

    #[test]
    fn landing_loading_encodes_the_same_profile_for_both_register_sets() {
        let mut live = Registers {
            objects: ObjectSelect(0xA0),
            mode: BgMode::AFFINE,
            mosaic: Mosaic(0x31),
            ..Registers::default()
        };
        live.mode7.select = Mode7Select(0x80);
        let mut next = Registers {
            settings: Setini(1),
            ..Registers::default()
        };
        next.main_screen.insert(Layer::Bg4);
        let [live_before, next_before] = [live, next];

        let snapshot = write_landing(&mut live, &mut next, LandingView::Loading).unwrap();
        for (registers, before, saved) in [
            (live, live_before, snapshot.live),
            (next, next_before, snapshot.next),
        ] {
            let expected = Registers {
                forced_blank: ForcedBlank::Active,
                objects: ObjectSelect(3),
                mode: BgMode::TILED,
                tilemaps: [
                    TilemapBase(0x51),
                    TilemapBase(0x49),
                    TilemapBase(0x5a),
                    TilemapBase(0),
                ],
                tile_bases: [TileBases(0), TileBases(4)],
                main_screen: [Layer::Bg1, Layer::Bg2, Layer::Bg3, Layer::Objects]
                    .into_iter()
                    .collect(),
                mode7: before.mode7,
                ..Registers::default()
            };
            assert_eq!(registers, expected);
            assert_eq!(read(&registers), Some(saved));
        }
    }

    #[test]
    fn the_flight_display_round_trips() {
        let mut registers = Registers {
            forced_blank: ForcedBlank::Active,
            objects: ObjectSelect(3),
            mode: BgMode(7),
            mosaic: Mosaic(1),
            ..Registers::default()
        };
        registers.main_screen.insert(Layer::Objects);
        let settings = read(&registers).unwrap();
        let mut encoded = registers;
        write(&mut encoded, &settings).unwrap();
        assert_eq!(read(&encoded), Some(settings));
    }
}
