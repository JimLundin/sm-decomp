//! The flight's drawing selection and plane in the PPU register mirrors.

use super::plane;
use crate::state::video::{
    BgMode, Brightness, Layer, Layers, Mode7Select, Registers, TileBases, TilemapBase,
};
use screens_flight::{FlightView, FrameReport, PlaneOverflow};
use types::brightness::Blanking;

pub(crate) fn write(registers: &mut Registers, report: &FrameReport) {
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
    let mut main = Layers::default();
    main.insert(Layer::Bg1);
    main.insert(Layer::Objects);
    registers.main_screen = main;
    registers.forced_blank = report.brightness.blanking == Blanking::Blanked;
    registers.brightness = Brightness(report.brightness.level.get());
    plane::write(registers, report.plane, report.origin);
}
