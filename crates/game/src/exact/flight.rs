use super::plane;
use crate::state::video::{BgMode, Layer, Mode7Select, Registers, TileBases, TilemapBase};
use scenes::flight::{FlightReport, FlightView, PlaneOverflow};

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
