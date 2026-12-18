use player::appearance::{AppearanceMoves, Figure};
use types::SoundRequest;

pub trait TouchdownReceivers {
    type Refusal;

    fn contact(&mut self, requests: &[SoundRequest]) -> Result<(), Self::Refusal>;

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), Self::Refusal>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchdownPublication<'a> {
    pub requests: &'a [SoundRequest],
    pub moves: AppearanceMoves,
    pub completed: Figure,
}

impl TouchdownPublication<'_> {
    pub fn publish<R: TouchdownReceivers>(&self, receivers: &mut R) -> Result<(), R::Refusal> {
        // Spec: TouchdownPublication.
        receivers.contact(self.requests)?;
        receivers.landing_graphics(self.moves, self.completed)
    }
}
