use super::Fault;
use crate::production::played::station::ActorFault;
use crate::{exact::encode::tiles, state::video::NmiBatch};
use actors::bosses::ridley::RidleyRun;
use actors::bosses::ridley::fight::RibLook;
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
    tiles::queue_ribs(batch, strips);
    Ok(())
}
