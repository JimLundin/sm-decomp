use player::appearance::{AppearanceMoves, Figure};
use sound::EffectOffer;

pub trait TouchdownReceivers {
    type Refusal;

    fn contact(&mut self, offers: &[EffectOffer]) -> Result<(), Self::Refusal>;

    fn landing_graphics(
        &mut self,
        moves: AppearanceMoves,
        completed: Figure,
    ) -> Result<(), Self::Refusal>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchdownPublication {
    pub offers: Vec<EffectOffer>,
    pub moves: AppearanceMoves,
    pub completed: Figure,
}

impl TouchdownPublication {
    pub fn publish<R: TouchdownReceivers>(&self, receivers: &mut R) -> Result<(), R::Refusal> {
        receivers.contact(&self.offers)?;
        receivers.landing_graphics(self.moves, self.completed)
    }
}
