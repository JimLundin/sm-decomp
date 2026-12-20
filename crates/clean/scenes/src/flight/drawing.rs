use crate::flight::state::{
    Drifter, FlightSprite, FlightSprites, Place, Scene, SpriteColourRows, SpriteLooks, VortexLook,
    VortexProgram, WholePlace, whole_pixels,
};
use render::budget::{self, Placing};
use render::sprite::{
    SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrame,
    SpriteFrameOrder, SpriteLayer, SpriteRank, SpriteRequestIndex, SpriteRequestOutcome,
    SpriteSpan, SpriteWindow, frame,
};

const FIRST_CINEMATIC_ROW: i16 = -128;
const LAST_CINEMATIC_ROW: i16 = 382;

pub const CINEMATIC_SPRITE_WINDOW: SpriteWindow = SpriteWindow {
    rows: SpriteSpan::new(FIRST_CINEMATIC_ROW, LAST_CINEMATIC_ROW)
        .expect("the cinematic window has ordered rows"),
    columns: None,
};

pub const DRAW_ORDER: [FlightSprite; 6] = [
    FlightSprite::RushingStars,
    FlightSprite::Drifting(Drifter::LargeAsteroids),
    FlightSprite::Drifting(Drifter::Station),
    FlightSprite::Drifting(Drifter::SmallAsteroids),
    FlightSprite::Vortex,
    FlightSprite::Drifting(Drifter::DistantStars),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    RushingStars,
    Drifting(Drifter),
    Vortex(VortexLook),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawnSprite {
    pub appearance: Appearance,
    pub place: WholePlace,
    pub request: SpriteRequestIndex,
}

pub fn drawn(
    sprites: &FlightSprites,
    scene: &Scene,
    sprite_budget: budget::Rules,
) -> (Vec<DrawnSprite>, SpriteFrame) {
    let (appearances, requests): (Vec<_>, Vec<_>) = DRAW_ORDER
        .into_iter()
        .zip(0_u8..)
        .filter_map(|(kind, index)| {
            let rank = SpriteRank::new(index).unwrap_or(SpriteRank::of::<0>());
            let (appearance, place) = placed(sprites, &scene.vortex, kind)?;
            let request = SpriteDrawRequest {
                rank,
                colours: SpriteColours::Replaced(colour_row(scene.colours, appearance)),
                clip: SpriteClip::Parks,
                window: Some(CINEMATIC_SPRITE_WINDOW),
                ..SpriteDrawRequest::unclipped(
                    SpriteLayer::SceneObjects,
                    look(&scene.looks, appearance),
                    whole_pixels(place),
                    Placing::Capped,
                )
            };
            Some((appearance, request))
        })
        .unzip();
    let sprite_frame = frame(
        sprite_budget,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &requests,
    );
    let shown = appearances
        .into_iter()
        .zip(requests)
        .zip(&sprite_frame.outcomes)
        .enumerate()
        .filter_map(|(index, ((appearance, request), outcome))| {
            if matches!(outcome, SpriteRequestOutcome::Admitted { .. }) {
                Some(DrawnSprite {
                    appearance,
                    place: request.place,
                    request: SpriteRequestIndex(index),
                })
            } else {
                None
            }
        })
        .collect();
    (shown, sprite_frame)
}

fn placed(
    sprites: &FlightSprites,
    program: &VortexProgram,
    kind: FlightSprite,
) -> Option<(Appearance, Place)> {
    match kind {
        FlightSprite::RushingStars => sprites
            .rushing_stars
            .map(|stars| (Appearance::RushingStars, stars.place)),
        FlightSprite::Drifting(drifter) => {
            sprites.drifting[drifter].map(|sprite| (Appearance::Drifting(drifter), sprite.place))
        }
        FlightSprite::Vortex => {
            let vortex = sprites.vortex?;
            let &look = program.showing(vortex.cursor?)?;
            Some((Appearance::Vortex(look), vortex.motion.place))
        }
    }
}

fn look(looks: &SpriteLooks, appearance: Appearance) -> &SpriteFigure {
    match appearance {
        Appearance::RushingStars => &looks.rushing_stars,
        Appearance::Drifting(drifter) => &looks.drifting[drifter],
        Appearance::Vortex(look) => &looks.vortex[look],
    }
}

fn colour_row(colours: SpriteColourRows, appearance: Appearance) -> SpriteColourRow {
    match appearance {
        Appearance::RushingStars => colours.rushing_stars,
        Appearance::Drifting(drifter) => colours.drifting[drifter],
        Appearance::Vortex(_) => colours.vortex,
    }
}

#[cfg(test)]
mod tests;
