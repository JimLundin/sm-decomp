#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedState {
    FrontEnd(Box<crate::production::played::front_end::Continuation>),
    Played(Box<crate::production::played::State>),
    Escape(Box<crate::production::escape_departure::State>),
    Blackout(Box<crate::production::blackout::State>),
    Systems {
        world: Box<crate::State>,
        selection: crate::production::Selection,
    },
}
