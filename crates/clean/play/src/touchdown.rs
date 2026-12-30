use player::appearance::{AppearanceMoves, Figure};
use sound::EffectOffer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TouchdownPublication {
    pub offers: Vec<EffectOffer>,
    pub moves: AppearanceMoves,
    pub completed: Figure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchdownLanding {
    moves: AppearanceMoves,
    completed: Figure,
}

impl TouchdownPublication {
    pub fn contact<E, F: FnOnce(&[EffectOffer]) -> Result<(), E>>(
        &self,
        contact: F,
    ) -> Result<TouchdownLanding, E> {
        contact(&self.offers)?;
        Ok(TouchdownLanding {
            moves: self.moves,
            completed: self.completed,
        })
    }
}

impl TouchdownLanding {
    pub fn landing_graphics<E, F: FnOnce(AppearanceMoves, Figure) -> Result<(), E>>(
        self,
        landing: F,
    ) -> Result<(), E> {
        landing(self.moves, self.completed)
    }
}
