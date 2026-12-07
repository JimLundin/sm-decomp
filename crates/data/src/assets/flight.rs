pub use render::plane::{PlaneAngle, PlaneZoom};
pub use scenes::flight::state::{
    Drift, Drifter, Keystroke, LabelPlace, LabelProgram, Look, PieceOffset, RushSpeed, Scene,
    SceneSetup, SceneTurn, SpriteLooks, SpritePlacement, SpriteWrap, TypedLetter, VortexLook,
    VortexProgram, WholePlace,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteArt {
    pub map: crate::spritemap::Spritemap,
    pub palette: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpritePictures {
    pub rushing: SpriteArt,
    pub large_asteroids: SpriteArt,
    pub station: SpriteArt,
    pub small_asteroids: SpriteArt,
    pub vortex: SpriteArt,
    pub distant_stars: SpriteArt,
    pub alternate_vortex: crate::spritemap::Spritemap,
}

impl SpritePictures {
    #[must_use]
    pub const fn drifting(&self, kind: Drifter) -> &SpriteArt {
        match kind {
            Drifter::Station => &self.station,
            Drifter::SmallAsteroids => &self.small_asteroids,
            Drifter::LargeAsteroids => &self.large_asteroids,
            Drifter::DistantStars => &self.distant_stars,
        }
    }

    #[must_use]
    pub const fn vortex_look(&self, look: VortexLook) -> &crate::spritemap::Spritemap {
        match look {
            VortexLook::First => &self.vortex.map,
            VortexLook::Second => &self.alternate_vortex,
        }
    }
}
