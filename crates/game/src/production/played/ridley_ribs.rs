use crate::{exact::ridley_ribs, state::video::NmiBatch};
use boss_ceres_ridley::{RibLook, RidleyRun};
use data::assets::ridley_ribs::Art;

pub(super) fn queue(batch: &mut NmiBatch, ridley: Option<&RidleyRun>, art: &Art) {
    let Some(reveal) = ridley.and_then(|run| run.rib_reveal) else {
        return;
    };
    let strips = match reveal {
        RibLook::Closed => &art.closed,
        RibLook::PartlyOpen => &art.partly_open,
        RibLook::Wide => &art.wide,
    };
    ridley_ribs::queue(batch, strips);
}
