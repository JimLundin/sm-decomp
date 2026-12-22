use std::borrow::Borrow;

use enum_map::EnumMap;
use render::budget::{Pieces, Placing, Rules, SlotsUsed};
use render::sprite::{
    SpriteColours, SpriteContribution, SpriteContributionRefused, SpriteDrawRequest, SpriteFigure,
    SpriteFrameOrder, SpriteLayer, contribution,
};
use types::Pair;

use crate::countdown::CountdownPicture;
use crate::figures::{
    COUNTDOWN_COLOURS, Digit, FIGURES, Figure, FigurePieces, PlacedFigure, placed_figures,
    total_pieces,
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
            time: pieces_of(&self.time),
            digits: EnumMap::from_fn(|digit| pieces_of(&self.digits[digit])),
        }
    }
}

fn pieces_of(figure: &SpriteFigure) -> Pieces {
    Pieces(u16::try_from(figure.pieces().len()).unwrap_or(u16::MAX))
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

impl CountdownPicture {
    pub fn sprite_contribution<Art: Borrow<CountdownArt>, ArtRefusal>(
        self,
        art: impl FnOnce() -> Result<Art, ArtRefusal>,
        rules: Rules,
        from: SlotsUsed,
    ) -> Result<CountdownContribution, CountdownRefusal<ArtRefusal>> {
        match self {
            Self::Kept => Ok(CountdownContribution::Kept),
            Self::Absent => art()
                .map(|_| CountdownContribution::Absent)
                .map_err(CountdownRefusal::Art),
            Self::Shown { place, time } => {
                let artwork = art().map_err(CountdownRefusal::Art)?;
                placed(artwork.borrow(), &placed_figures(place, time), rules, from)
            }
        }
    }
}

fn placed<ArtRefusal>(
    art: &CountdownArt,
    figures: &[PlacedFigure; FIGURES],
    rules: Rules,
    from: SlotsUsed,
) -> Result<CountdownContribution, CountdownRefusal<ArtRefusal>> {
    let _ = total_pieces(figures, &art.pieces()).ok_or(CountdownRefusal::TooManyPieces)?;
    let requests = figures.map(|placed| request(art, placed));
    contribution(rules, &countdown_order(), from, &requests)
        .map(CountdownContribution::Placed)
        .map_err(CountdownRefusal::Budget)
}

fn request(art: &CountdownArt, placed: PlacedFigure) -> SpriteDrawRequest<'_> {
    SpriteDrawRequest {
        colours: SpriteColours::Replaced(COUNTDOWN_COLOURS.row()),
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::Countdown,
            art.of(placed.figure),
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
