#![cfg(not(doctest))]

pub mod arrival;
pub mod blackout;
pub mod boot;
pub mod clip;
pub mod cut;
pub mod discovery;
pub mod explosion;
pub mod fade_rhythm;
mod fading;
pub mod file_select;
pub mod flashback;
pub mod flight;
pub mod hold;
pub mod intro;
pub mod menu;
mod music;
pub mod options;
pub mod playback;
pub mod refusal;
pub mod timeline;
pub mod title;
pub mod zebes;

use render::budget::Placing;
use render::sprite::{
    SpriteArtBase, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteLayer,
    SpriteRank, SpriteSpan, SpriteWindow,
};
use render::{ActorSet, ColourOwner, OwnerSets, SpriteSet};
use types::Pair;

const FIRST_CINEMATIC_ROW: i16 = -128;
const LAST_CINEMATIC_ROW: i16 = 382;

pub const CINEMATIC_SPRITE_WINDOW: SpriteWindow = SpriteWindow {
    rows: SpriteSpan::new(FIRST_CINEMATIC_ROW, LAST_CINEMATIC_ROW)
        .expect("the cinematic window has ordered rows"),
    columns: None,
};

pub struct CinematicSpritePolicy {
    rank: SpriteRank,
    window: Option<SpriteWindow>,
}

impl CinematicSpritePolicy {
    pub const LAYER: SpriteLayer = SpriteLayer::SceneObjects;

    #[must_use]
    pub const fn windowed(rank: SpriteRank) -> Self {
        Self {
            rank,
            window: Some(CINEMATIC_SPRITE_WINDOW),
        }
    }

    #[must_use]
    pub const fn unwindowed(rank: SpriteRank) -> Self {
        Self { rank, window: None }
    }

    #[must_use]
    pub const fn request(
        self,
        figure: SpriteFigure,
        place: Pair<i16>,
        owner: ColourOwner,
    ) -> SpriteDrawRequest {
        SpriteDrawRequest {
            layer: Self::LAYER,
            rank: self.rank,
            figure,
            place,
            colours: SpriteColours::Owner(owner),
            art_base: SpriteArtBase::ZERO,
            placing: Placing::Capped,
            clip: SpriteClip::Parks,
            window: self.window,
        }
    }
}

fn cinematic_owner_sets(sets: impl IntoIterator<Item = SpriteSet>) -> OwnerSets {
    OwnerSets {
        beam: SpriteSet::FIRST,
        suit: SpriteSet::FIRST,
        flashing: SpriteSet::FIRST,
        common: SpriteSet::FIRST,
        actors_by_number: sets.into_iter().map(ActorSet::Sprite).map(Some).collect(),
    }
}
