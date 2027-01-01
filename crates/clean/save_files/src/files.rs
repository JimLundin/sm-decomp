use crate::state::{PendingAction, SaveFilesState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveFiles<F> {
    pub format: F,
    pub state: SaveFilesState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    UnencodableButton(types::ControllerButton),
    ActionPending,
    MenuUninspected,
    NoActiveSlot,
    NoRunStarted,
    NothingToComplete,
    UnfinishedFrame,
}

impl<F> SaveFiles<F> {
    #[must_use]
    pub const fn new(format: F, state: SaveFilesState) -> Self {
        Self { format, state }
    }

    pub(crate) const fn admit(&self) -> Result<(), Refusal> {
        match self.state.pending {
            PendingAction::Idle => Ok(()),
            PendingAction::Choice(_) | PendingAction::Write { .. } => Err(Refusal::ActionPending),
        }
    }
}
