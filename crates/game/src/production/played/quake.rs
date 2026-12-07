use super::Fault;
use effects::quake::{Effects, Opportunity, Outcome, ShakeOrder, State, Time};

pub(super) const fn stop(quake: &mut State) {
    effects::quake::start_or_stop(quake, ShakeOrder::Stop);
}

pub(super) fn update(quake: &mut State) -> Result<Effects, Fault> {
    match effects::quake::step(quake, Opportunity::Ordinary, Time::Running) {
        Outcome::Updated(effects) => Ok(effects),
        Outcome::NoOpportunity | Outcome::Unsupported => Err(Fault::Quake),
    }
}

#[cfg(test)]
mod tests;
