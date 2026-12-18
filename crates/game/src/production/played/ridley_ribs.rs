use super::Fault;
use crate::production::played::station::ActorFault;
use crate::{exact::ridley_ribs, state::video::NmiBatch};
use actors::ceres::{RibLook, RidleyRun};
use data::assets::ridley_ribs::Art;

pub(super) fn queue(
    batch: &mut NmiBatch,
    ridley: Option<&RidleyRun>,
    art: Option<&Art>,
) -> Result<(), Fault> {
    let Some(reveal) = ridley.and_then(|run| run.rib_reveal) else {
        return Ok(());
    };
    let art = art.ok_or(Fault::Actor(ActorFault::RIDLEY_RIBS))?;
    let strips = match reveal {
        RibLook::Closed => &art.closed,
        RibLook::PartlyOpen => &art.partly_open,
        RibLook::Wide => &art.wide,
    };
    ridley_ribs::queue(batch, strips);
    Ok(())
}
