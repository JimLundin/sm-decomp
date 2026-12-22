use super::Fault;
use crate::production::played::station::ActorFault;
use crate::{exact::encode::ridley, state::video::NmiBatch};
use actors::bosses::ridley::RidleyRun;
use data::assets::ridley_ribs::Art;

pub(super) fn queue(
    batch: &mut NmiBatch,
    run: Option<&RidleyRun>,
    art: Option<&Art>,
) -> Result<(), Fault> {
    let Some(reveal) = run.and_then(|current| current.rib_reveal) else {
        return Ok(());
    };
    art.and_then(|sheet| ridley::queue_ribs(batch, reveal, sheet))
        .ok_or(Fault::Actor(ActorFault::RIDLEY_RIBS))
}
