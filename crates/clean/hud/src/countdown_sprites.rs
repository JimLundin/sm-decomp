use std::borrow::Borrow;

use enum_map::EnumMap;
use render::budget::{Pieces, Placing, Rules, SlotsUsed};
use render::sprite::{
    SpriteClip, SpriteColours, SpriteContribution, SpriteContributionRefused, SpriteDrawRequest,
    SpriteFigure, SpriteFrameOrder, SpriteLayer, SpritePicture, SpriteRank, contribution,
};
use types::Pair;

use crate::countdown::CountdownPicture;
use crate::figures::{
    COUNTDOWN_COLOURS, Digit, FIGURES, Figure, FigurePieces, PlacedFigure, placed_figures,
    total_pieces,
};

const COUNTDOWN_RANK: SpriteRank = SpriteRank::of::<0>();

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
        // Spec: CountdownInTheSharedPicture.
        match self {
            Self::Kept => Ok(CountdownContribution::Kept),
            Self::Absent => art()
                .map(|_| CountdownContribution::Absent)
                .map_err(CountdownRefusal::Art),
            Self::Shown { place, time } => {
                let art = art().map_err(CountdownRefusal::Art)?;
                placed(art.borrow(), &placed_figures(place, time), rules, from)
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
    total_pieces(figures, &art.pieces()).ok_or(CountdownRefusal::TooManyPieces)?;
    let requests = figures.map(|placed| request(art, placed));
    contribution(rules, &countdown_order(), from, &requests)
        .map(CountdownContribution::Placed)
        .map_err(CountdownRefusal::Budget)
}

fn request(art: &CountdownArt, placed: PlacedFigure) -> SpriteDrawRequest<'_> {
    SpriteDrawRequest {
        layer: SpriteLayer::Countdown,
        rank: COUNTDOWN_RANK,
        figure: art.of(placed.figure),
        place: Pair {
            x: placed.at.x.cast_signed(),
            y: placed.at.y.cast_signed(),
        },
        colours: SpriteColours::Replaced(COUNTDOWN_COLOURS.row()),
        art_base: SpritePicture::FIRST,
        placing: Placing::Capped,
        clip: SpriteClip::Wraps,
        window: None,
    }
}

fn countdown_order() -> SpriteFrameOrder {
    SpriteFrameOrder::new(vec![SpriteLayer::Countdown])
        .unwrap_or(SpriteFrameOrder::ANY_OTHER_SCREEN)
}

#[cfg(test)]
mod tests;
