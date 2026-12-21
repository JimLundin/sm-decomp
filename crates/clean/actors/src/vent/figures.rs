use enum_map::EnumMap;
use render::budget::Placing;
use render::sprite::{
    SpriteActorDepth, SpriteArtBase, SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest,
    SpriteFigure, SpriteLayer, SpriteRank,
};
use types::Pair;

use crate::population::contact::FigureContactReactions;
use crate::vent::puff::{PUFF_FIGURES, PuffFigure, VentFacing};

static EMPTY_FIGURE: SpriteFigure = SpriteFigure::EMPTY;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VentFigures {
    pub placed: SpriteFigure,
    pub placed_reactions: Option<FigureContactReactions>,
    pub puffs: EnumMap<VentFacing, [SpriteFigure; PUFF_FIGURES]>,
    pub puff_reactions: Option<FigureContactReactions>,
}

impl VentFigures {
    #[must_use]
    pub fn puff(&self, facing: VentFacing, figure: PuffFigure) -> &SpriteFigure {
        self.puffs[facing]
            .get(figure.index())
            .unwrap_or(&EMPTY_FIGURE)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VentDrawStyle {
    pub depth: SpriteActorDepth,
    pub rank: SpriteRank,
    pub colour_row: SpriteColourRow,
    pub art_base: SpriteArtBase,
    pub placing: Placing,
    pub clip: SpriteClip,
}

impl VentDrawStyle {
    pub(crate) const fn request(
        self,
        figure: &SpriteFigure,
        place: Pair<i16>,
    ) -> SpriteDrawRequest<'_> {
        SpriteDrawRequest {
            layer: SpriteLayer::Actors(self.depth),
            rank: self.rank,
            figure,
            place,
            colours: SpriteColours::Joined(self.colour_row),
            art_base: self.art_base,
            placing: self.placing,
            clip: self.clip,
            window: None,
        }
    }
}
