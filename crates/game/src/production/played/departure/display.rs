use super::{explosion, zebes};
use crate::state::video::{
    BgMode, Brightness, ColourMath, ColourWrite, Layer, Layers, Mode7Select, Mosaic, Oam,
    Registers, TileBases, TilemapBase, Video, Windows,
};
use types::Pair;

pub(super) fn select(registers: &mut Registers, view: screens_zebes::FlightView) {
    let flat = view == screens_zebes::FlightView::MosaicPage;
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
    if view != screens_zebes::FlightView::SpritesOnly {
        main.insert(Layer::Bg1);
    }
    registers.main_screen = main;
    registers.sub_screen = Layers::default();
}

pub(super) fn opening(video: &mut Video, view: screens_zebes::FlightView) {
    select(&mut video.committed, view);
    select(&mut video.batch.registers, view);
}

fn light(registers: &mut Registers, shown: Option<u8>) {
    registers.forced_blank = shown.is_none();
    registers.brightness = Brightness(shown.unwrap_or(0));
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
    light(
        regs,
        match state.scene.light {
            screens_explosion::explosion::Light::Blanked => None,
            screens_explosion::explosion::Light::Shown(level) => Some(level.get()),
        },
    );
    crate::exact::plane::write(regs, transform, pivot);
    publish(video, &state.colours, &state.oam);
}

pub(super) fn flight(video: &mut Video, state: &zebes::State, out: &zebes::Output) {
    let picture = &out.scene.picture;
    let regs = &mut video.batch.registers;
    select(regs, picture.view);
    light(
        regs,
        match picture.light {
            screens_zebes::Brightness::Blanked => None,
            screens_zebes::Brightness::Shown(level) => Some(level.get()),
        },
    );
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
