#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedState {
    Escape(Box<crate::production::escape_departure::State>),
    Blackout(Box<crate::production::blackout::State>),
    Intro(Box<crate::production::played::intro::State>),
    Discovery(Box<scenes::discovery::state::DiscoveryState>),
    Systems {
        world: Box<crate::State>,
        selection: crate::production::Selection,
    },
}
