use super::{explosion, zebes};
use crate::exact::encode::{display, light, plane};
use crate::state::video::{Oam, Video};

pub(super) fn opening(video: &mut Video, view: scenes::zebes::ZebesView) {
    display::open_zebes(video, view);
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
    light::write(regs, state.scene.light);
    plane::write(regs, transform, pivot);
    publish(video, &state.colours, &state.oam);
}

pub(super) fn flight(video: &mut Video, state: &zebes::State, out: &zebes::Output) {
    let picture = &out.scene.picture;
    display::write_zebes(&mut video.batch.registers, picture);
    if out.pages.is_some() {
        display::setup_flight(video);
    }
    publish(video, &state.colours, &state.oam);
}
