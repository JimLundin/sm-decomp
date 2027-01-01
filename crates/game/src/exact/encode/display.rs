use crate::exact::art::VideoFault;
use crate::exact::vram_map::{VideoLayout, ZebesTarget, place};
use crate::state::video::{
    self, BgMode, ColourMath, ColourMathLayers, ColourMathSelect, ColourWrite, Layer, Layers,
    Mode7, Mode7Select, Mosaic, NmiBatch, Registers, Scroll, TileBases, TilemapBase, Video,
    VramWord, Windows,
};
use render::light::ScreenLight;
use rooms::landing_load::{
    self, BackgroundMode, Bg3Placement, ColourBlending, Display, DisplaySettings, LandingView,
    MosaicSize, ObjectSizes, Scanning, TileSize, WindowMask,
};
use rooms::shaft_entry::state::AffineView;
use scenes::flight::{FlightReport, FlightView, PlaneOverflow};
use scenes::zebes::{CinematicView, ZebesPublication};
use types::{Pair, Px, Set, set_of};

#[derive(Clone, Copy, Debug)]
pub enum RoomDisplay {
    Encode,
    Discard,
}

impl RoomDisplay {
    pub(crate) const fn should_encode(self) -> bool {
        matches!(self, Self::Encode)
    }

    pub(crate) fn stage(self, write: impl FnOnce()) {
        if self.should_encode() {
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

#[derive(Clone, Copy)]
pub(crate) struct ShaftScroll {
    pub(crate) affine: AffineView,
    pub(crate) pixels: Pair<Px>,
    pub(crate) publication: rooms::doors::PassagePublication,
}

pub(crate) const fn prepare_front_scroll(video: &mut Video, pixels: Pair<Px>) {
    video
        .batch
        .registers
        .scroll_front(Scroll::from_pixels(pixels));
}

impl RoomDisplay {
    pub(crate) const fn carry_shaft(self, video: &mut Video, shaft: Option<ShaftScroll>) {
        if let Some(
            active @ ShaftScroll {
                affine: AffineView::On,
                ..
            },
        ) = shaft
        {
            active.carry(self, video);
        }
    }
}

impl ShaftScroll {
    const fn carry(self, sink: RoomDisplay, video: &mut Video) {
        if self.publication.should_publish() {
            video
                .published
                .scroll_front(Scroll::from_pixels(self.pixels).latched());
        }
        if sink.should_encode() {
            let [front, ..] = video.published.scroll;
            video.committed.scroll_front(front);
        }
    }
}

pub(crate) const fn stage_back_scroll(
    video: &mut Video,
    back: super::staged::Staged<&Pair<Px>, Option<&Pair<Px>>>,
) {
    video
        .batch
        .registers
        .scroll_back(Scroll::from_pixels(*back.prepared));
    if let Some(published) = back.published {
        video.publish_back_scroll(*published);
    }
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
        None
    } else {
        settings_registers(registers, settings, size, mode)
    }
}

fn settings_registers(
    registers: &Registers,
    settings: &DisplaySettings,
    size: u8,
    mode: u8,
) -> Option<Registers> {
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
) -> Result<Display, VideoFault> {
    let settings = landing(view);
    live.apply_display(&settings)?;
    next.apply_display(&settings)?;
    Ok(Display {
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

pub(crate) const fn begin_ceres_flight(
    video: &mut Video,
    sprites: render::budget::Rules,
    light: Option<ScreenLight>,
) {
    let objects = video::ObjectSelect::standard(0);
    video.batch.begin_sprite_table(sprites);
    video.seed_objects(objects);
    if let Some(start) = light {
        super::light::write(&mut video.batch.registers, start);
        super::light::write(&mut video.committed, start);
        super::light::write(&mut video.published, start);
    }
}

pub(crate) fn write_flight(batch: &mut NmiBatch, report: &FlightReport) {
    batch.queue_fixed_colour(ColourWrite::rgb(super::colours::fixed(report.flash)));
    let registers = &mut batch.registers;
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
    registers.show_flight_background(&background);
    super::light::write(registers, report.brightness);
    super::plane::write(registers, report.plane, report.origin);
}

pub(crate) fn open_zebes(video: &mut crate::state::video::Video, view: CinematicView) {
    let display = ZebesDisplay::for_view(view);
    display.write(&mut video.committed);
    display.write(&mut video.batch.registers);
}

pub(crate) fn setup_flight(video: &mut crate::state::video::Video) {
    video.batch.setup_zebes();
    video.committed.latch_mode7(video.batch.registers.mode7);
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
    fn for_view(view: CinematicView) -> Self {
        const AFFINE: BackgroundRegisters = BackgroundRegisters {
            mode: BgMode::AFFINE,
            tilemap: TilemapBase(0),
            tiles: TileBases(0),
            overflow: Mode7Select(0x80),
        };
        let scenery = || Layers::from_iter([Layer::Bg1, Layer::Objects]);
        match view {
            CinematicView::MosaicPage => {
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
            CinematicView::ShipWithSprites => Self {
                background: AFFINE,
                main_screen: scenery(),
            },
            CinematicView::SpritesOnly => Self {
                background: AFFINE,
                main_screen: Layers::from_iter([Layer::Objects]),
            },
        }
    }

    fn write(&self, registers: &mut Registers) {
        registers.show_zebes(self);
    }
}

pub(crate) fn select_zebes(registers: &mut Registers, view: CinematicView) {
    ZebesDisplay::for_view(view).write(registers);
}

pub(crate) fn blackout_sprites_only(video: &mut Video) {
    video.batch.registers.show_sprites_only();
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
    registers.show_mosaic(Mosaic(picture.mosaic.get().saturating_sub(1) << 4 | 1));
}

impl NmiBatch {
    fn setup_zebes(&mut self) {
        self.registers.clear_zebes_effects();
        self.fixed_colour = ColourWrite::CLEAR;
    }
}

impl Registers {
    pub fn apply_display(&mut self, settings: &DisplaySettings) -> Result<(), VideoFault> {
        *self = prepared_registers(self, settings).ok_or(VideoFault::DisplayUnsupported)?;
        Ok(())
    }

    pub(crate) fn clear_gunship_flash(&mut self) {
        self.colour_math = ColourMath::default();
    }

    pub(crate) const fn enable_gunship_flash(&mut self) {
        const FLASH_LAYERS: u8 = 0x31;
        self.colour_math = ColourMath {
            select: ColourMathSelect(0),
            layers: ColourMathLayers(FLASH_LAYERS),
            fixed: self.colour_math.fixed,
        };
    }

    fn show_flight_background(&mut self, background: &BackgroundRegisters) {
        let [_, second, third, fourth] = self.tilemaps;
        let [_, back_bases] = self.tile_bases;
        self.tilemaps = [background.tilemap, second, third, fourth];
        self.tile_bases = [background.tiles, back_bases];
        self.main_screen = Layers::from_iter([Layer::Bg1, Layer::Objects]);
        self.mode = background.mode;
        self.mode7 = background.mode7(self.mode7);
    }

    fn show_zebes(&mut self, display: &ZebesDisplay) {
        let background = &display.background;
        self.tilemaps = [
            background.tilemap,
            TilemapBase(0),
            TilemapBase(0),
            TilemapBase(0),
        ];
        self.tile_bases = [background.tiles, TileBases(0)];
        self.main_screen = display.main_screen;
        self.sub_screen = Layers::default();
        self.mode = background.mode;
        self.mode7 = background.mode7(self.mode7);
    }

    fn show_sprites_only(&mut self) {
        self.mode = BgMode(1 | BG3_FRONT);
        self.main_screen = Layers::from_iter([Layer::Objects]);
        self.sub_screen = Layers::default();
        self.main_window_mask = Layers::default();
        self.sub_window_mask = Layers::default();
        self.colour_math = ColourMath {
            layers: ColourMathLayers::default(),
            select: ColourMathSelect::default(),
            fixed: self.colour_math.fixed,
        };
    }

    pub(crate) const fn scroll_front(&mut self, front: Scroll) {
        let [_, back, third, fourth] = self.scroll;
        self.scroll = [front, back, third, fourth];
    }

    pub(crate) const fn scroll_back(&mut self, back: Scroll) {
        let [front, _, third, fourth] = self.scroll;
        self.scroll = [front, back, third, fourth];
    }

    const fn latch_mode7(&mut self, mode7: Mode7) {
        self.mode7 = mode7;
    }

    const fn show_mosaic(&mut self, mosaic: Mosaic) {
        self.mosaic = mosaic;
    }

    fn clear_zebes_effects(&mut self) {
        self.windows = Windows::default();
        self.colour_math = ColourMath::default();
        self.sub_window_mask = Layers::default();
    }
}

#[cfg(test)]
mod tests;

pub(crate) const fn blackout_light(video: Option<&mut Video>, light: ScreenLight) {
    if let Some(output) = video {
        crate::exact::light::write(&mut output.batch.registers, light);
    }
}
pub(crate) fn stage_blackout_sprites(video: Option<&mut Video>) {
    if let Some(output) = video {
        blackout_sprites_only(output);
    }
}
