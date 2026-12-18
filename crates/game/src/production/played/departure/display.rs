use super::{explosion, zebes};
use crate::exact::encode::{colours, display, light, plane};
use crate::state::video::{Oam, Video};

pub(super) fn opening(video: &mut Video, view: scenes::zebes::ZebesView) {
    display::select_zebes(&mut video.committed, view);
    display::select_zebes(&mut video.batch.registers, view);
}

fn publish(video: &mut Video, palette: &render::Palette, oam: &Oam) {
    video.batch.cgram = colours::palette(palette);
    video.batch.oam = *oam;
    video.upload_oam_and_cgram();
    video.commit_registers();
}

pub(super) fn station(video: &mut Video, state: &explosion::State, out: &explosion::Output) {
    let Some((transform, pivot)) = out.plane else {
        return;
    };
    let regs = &mut video.batch.registers;
    light::write(regs, state.model.scene.light);
    plane::write(regs, transform, pivot);
    publish(
        video,
        &state.model.carried.palette,
        &state.model.carried.sprites,
    );
}

pub(super) fn flight(video: &mut Video, state: &zebes::State, out: &zebes::Output) {
    let picture = &out.scene.picture;
    let regs = &mut video.batch.registers;
    display::write_zebes(regs, picture);
    if out.pages.is_some() {
        display::setup_zebes(regs, &mut video.batch.fixed_colour);
        video.committed.mode7 = regs.mode7;
    }
    publish(video, &state.colours.palette, &state.oam);
}
