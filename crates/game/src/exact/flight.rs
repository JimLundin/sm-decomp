use super::plane;
use super::vram_map::{VideoLayout, ZebesTarget, place};
use crate::state::video::{
    BgMode, ColourMath, ColourWrite, Layer, Layers, Mode7Select, Mosaic, Registers, TileBases,
    TilemapBase, Windows,
};
use scenes::flight::{FlightReport, FlightView, PlaneOverflow};
use scenes::zebes::{ZebesPublication, ZebesView};
use types::Pair;

pub fn write(registers: &mut Registers, report: &FlightReport) {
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
    plane::write(registers, report.plane, report.origin);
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

pub(crate) fn write_zebes(registers: &mut Registers, picture: &ZebesPublication) {
    select_zebes(registers, picture.view);
    super::light::write(registers, picture.light);
    plane::write(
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
