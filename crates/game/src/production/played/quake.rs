use super::Fault;
use world_quake::{Effects, Opportunity, Outcome, ShakeOrder, State, Time};

pub(super) const fn stop(quake: &mut State) {
    world_quake::start_or_stop(quake, ShakeOrder::Stop);
}

pub(super) fn update(quake: &mut State) -> Result<Effects, Fault> {
    match world_quake::step(quake, Opportunity::Ordinary, Time::Running) {
        Outcome::Updated(effects) => Ok(effects),
        Outcome::NoOpportunity | Outcome::Unsupported => Err(Fault::Quake),
    }
}

#[cfg(test)]
mod tests;
