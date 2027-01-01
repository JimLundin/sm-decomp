use std::borrow::Borrow;

use enum_map::EnumMap;
use render::budget::{Placing, SlotsUsed};
use render::sprite::{
    SpriteColours, SpriteContribution, SpriteContributionRefused, SpriteDrawRequest, SpriteFigure,
    SpriteFrameInputs, SpriteFrameOrder, SpriteLayer, contribution,
};
use types::Pair;

use crate::countdown::CountdownPicture;
use crate::figures::{
    COUNTDOWN_OWNER, Digit, Figure, FigurePieces, PlacedFigure, placed_figures, total_pieces,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CountdownArt {
    pub time: SpriteFigure,
    pub digits: EnumMap<Digit, SpriteFigure>,
}

impl CountdownArt {
    #[must_use]
    pub fn of(&self, figure: Figure) -> &SpriteFigure {
        match figure {
            Figure::Time => &self.time,
            Figure::Digit(digit) => &self.digits[digit],
        }
    }

    #[must_use]
    pub fn pieces(&self) -> FigurePieces {
        FigurePieces {
            time: self.of(Figure::Time).count(),
            digits: EnumMap::from_fn(|digit| self.of(Figure::Digit(digit)).count()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CountdownContribution {
    Kept,
    Absent,
    Placed(SpriteContribution),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CountdownRefusal<ArtRefusal> {
    Art(ArtRefusal),
    TooManyPieces,
    Budget(SpriteContributionRefused),
}

impl<E> CountdownRefusal<E> {
    #[must_use]
    pub const fn missing_owner(&self) -> Option<render::NoOwnerSet> {
        match self {
            Self::Budget(SpriteContributionRefused::NoOwnerSet(owner)) => Some(*owner),
            Self::Art(_) | Self::TooManyPieces | Self::Budget(_) => None,
        }
    }
}

impl CountdownPicture {
    pub fn sprite_requests<Art: Borrow<CountdownArt>, ArtRefusal>(
        self,
        art: impl FnOnce() -> Result<Art, ArtRefusal>,
    ) -> Result<Option<Vec<SpriteDrawRequest>>, CountdownRefusal<ArtRefusal>> {
        match self {
            Self::Kept => Ok(None),
            Self::Absent => art()
                .map(|_| Some(Vec::new()))
                .map_err(CountdownRefusal::Art),
            Self::Shown { place, time } => {
                let artwork = art().map_err(CountdownRefusal::Art)?;
                let resolved = artwork.borrow();
                let figures = placed_figures(place, time);
                let _ = total_pieces(&figures, &resolved.pieces())
                    .ok_or(CountdownRefusal::TooManyPieces)?;
                Ok(Some(Vec::from(
                    figures.map(|placed| request(resolved, placed)),
                )))
            }
        }
    }

    pub fn sprite_contribution<Art: Borrow<CountdownArt>, ArtRefusal>(
        self,
        art: impl FnOnce() -> Result<Art, ArtRefusal>,
        inputs: SpriteFrameInputs<'_>,
        from: SlotsUsed,
    ) -> Result<CountdownContribution, CountdownRefusal<ArtRefusal>> {
        match self.sprite_requests(art)? {
            None => Ok(CountdownContribution::Kept),
            Some(requests) if requests.is_empty() => Ok(CountdownContribution::Absent),
            Some(requests) => contribution(inputs, &countdown_order(), from, &requests)
                .map(CountdownContribution::Placed)
                .map_err(CountdownRefusal::Budget),
        }
    }
}

fn request(art: &CountdownArt, placed: PlacedFigure) -> SpriteDrawRequest {
    SpriteDrawRequest {
        colours: SpriteColours::Owner(COUNTDOWN_OWNER),
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::Countdown,
            art.of(placed.figure).clone(),
            Pair {
                x: placed.at.x.cast_signed(),
                y: placed.at.y.cast_signed(),
            },
            Placing::Capped,
        )
    }
}

fn countdown_order() -> SpriteFrameOrder {
    SpriteFrameOrder::only(SpriteLayer::Countdown)
}

#[cfg(test)]
mod tests;
