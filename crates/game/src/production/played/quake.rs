use super::Fault;
use effects::quake::{Effects, Opportunity, Outcome, QuakePhase, ShakeOrder, State, Time};

pub(in crate::production) const AT_ARRIVAL: State = State {
    phase: QuakePhase(0),
    shake: None,
};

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
