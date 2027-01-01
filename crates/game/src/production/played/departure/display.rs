use super::{explosion, zebes};
use crate::exact::encode::{colours, display, light, plane};
use crate::state::video::{Oam, Video};

pub(super) fn opening(video: &mut Video, view: scenes::zebes::CinematicView) {
    display::open_zebes(video, view);
}

fn publish(video: &mut Video, palette: &render::Palette, &oam: &Oam) {
    video.batch.stage_cgram(&colours::palette(palette));
    video.batch.stage_oam(&oam);
    video.upload_oam();
    video.upload_cgram();
    video.commit_registers();
}

pub(super) fn station(video: &mut Video, state: &explosion::State, out: &explosion::Output) {
    if let Some(explosion::AffinePlane { transform, pivot }) = out.plane() {
        let regs = &mut video.batch.registers;
        light::write(regs, state.model.scene.light);
        plane::write(regs, transform, pivot);
        publish(
            video,
            &state.model.carried.palette,
            &crate::exact::sprites::table::encode(&state.model.carried.sprites, &video.batch.oam),
        );
    }
}

pub(in crate::production::played) fn flight(
    video: &mut Video,
    state: &zebes::State,
    scene: &scenes::zebes::ZebesReport,
) {
    display::write_zebes(&mut video.batch.registers, &scene.picture);
    if scene.requests.pages.is_some() {
        display::setup_flight(video);
    }
    publish(video, &state.colours.palette, &state.oam);
}
