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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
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

pub(crate) fn drawn(
    sprites: &FlightSprites,
    scene: &Scene,
    sprite_budget: budget::Rules,
) -> (Vec<DrawnSprite>, SpriteFrame) {
    let mut requests = Vec::new();
    let mut sprites_drawn = Vec::new();
    for (index, kind) in DRAW_ORDER.into_iter().enumerate() {
        let Some(rank) = u8::try_from(index).ok().and_then(SpriteRank::new) else {
            break;
        };
        let Some((appearance, place)) = placed(sprites, &scene.vortex, kind) else {
            continue;
        };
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
        sprites_drawn.push(DrawnSprite {
            appearance,
            place: request.place,
            request: SpriteRequestIndex(requests.len()),
        });
        requests.push(request);
    }
    let sprite_frame = frame(
        sprite_budget,
        &SpriteFrameOrder::only(SpriteLayer::SceneObjects),
        &requests,
    );
    sprites_drawn.retain(|sprite| {
        matches!(
            sprite_frame.outcomes.get(sprite.request.0),
            Some(SpriteRequestOutcome::Admitted { .. })
        )
    });
    (sprites_drawn, sprite_frame)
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
