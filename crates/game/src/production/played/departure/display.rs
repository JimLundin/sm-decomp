use super::{explosion, zebes};
use crate::state::video::{
    BgMode, ColourMath, ColourWrite, Layer, Layers, Mode7Select, Mosaic, Oam, Registers, TileBases,
    TilemapBase, Video, Windows,
};
use types::Pair;

pub(super) fn select(registers: &mut Registers, view: scenes::zebes::FlightView) {
    let flat = view == scenes::zebes::FlightView::MosaicPage;
    registers.mode = BgMode(if flat { 1 } else { 7 });
    registers.mode7.select = Mode7Select(if flat { 0 } else { 0x80 });
    registers.tilemaps = [
        TilemapBase(if flat { 0x5c } else { 0 }),
        TilemapBase(0),
        TilemapBase(0),
        TilemapBase(0),
    ];
    registers.tile_bases = [TileBases(if flat { 6 } else { 0 }), TileBases(0)];
    let mut main = Layers::default();
    main.insert(Layer::Objects);
    if view != scenes::zebes::FlightView::SpritesOnly {
        main.insert(Layer::Bg1);
    }
    registers.main_screen = main;
    registers.sub_screen = Layers::default();
}

pub(super) fn opening(video: &mut Video, view: scenes::zebes::FlightView) {
    select(&mut video.committed, view);
    select(&mut video.batch.registers, view);
}

fn publish(video: &mut Video, colours: &zebes::Colours, oam: &Oam) {
    video.batch.cgram = colours.cgram();
    video.batch.oam = *oam;
    video.upload_oam_and_cgram();
    video.commit_registers();
}

pub(super) fn station(video: &mut Video, state: &explosion::State, out: &explosion::Output) {
    let Some((transform, pivot)) = out.plane else {
        return;
    };
    let regs = &mut video.batch.registers;
    crate::exact::light::write(regs, state.scene.light);
    crate::exact::plane::write(regs, transform, pivot);
    publish(video, &state.colours, &state.oam);
}

pub(super) fn flight(video: &mut Video, state: &zebes::State, out: &zebes::Output) {
    let picture = &out.scene.picture;
    let regs = &mut video.batch.registers;
    select(regs, picture.view);
    crate::exact::light::write(regs, picture.light);
    crate::exact::plane::write(
        regs,
        picture.plane,
        Pair {
            x: picture.origin.x,
            y: picture.origin.y,
        },
    );
    regs.mosaic = Mosaic(picture.mosaic.get().saturating_sub(1) << 4 | 1);
    if out.pages.is_some() {
        regs.windows = Windows::default();
        regs.colour_math = ColourMath::default();
        regs.sub_window_mask = Layers::default();
        video.batch.fixed_colour = [ColourWrite(0x20), ColourWrite(0x40), ColourWrite(0x80)];
        video.committed.mode7 = regs.mode7;
    }
    publish(video, &state.colours, &state.oam);
}
