use crate::CinematicSpritePolicy;
use crate::flight::state::{
    Drifter, FlightSprite, FlightSprites, Place, Scene, SpriteColourRows, SpriteLooks, VortexLook,
    VortexProgram, WholePlace, whole_pixels,
};
use render::budget;
use render::sprite::{
    SpriteColourRow, SpriteDrawRequest, SpriteFigure, SpriteFrame, SpriteFrameOrder, SpriteLayer,
    SpriteRank, SpriteRequestIndex, SpriteRequestOutcome, frame,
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

pub(super) struct FlightPicture {
    pub sprites: Vec<DrawnSprite>,
    pub sprite_frame: SpriteFrame,
}

pub(super) fn drawn(
    sprites: &FlightSprites,
    scene: &Scene,
    sprite_budget: budget::Rules,
) -> FlightPicture {
    let mut requests = Vec::new();
    let mut sprites_drawn = Vec::new();
    for (index, kind) in DRAW_ORDER.into_iter().enumerate() {
        let Some(rank) = u8::try_from(index).ok().and_then(SpriteRank::new) else {
            break;
        };
        if let Some(SpriteOffer { appearance, place }) = offered(sprites, &scene.vortex, kind) {
            let request = request(scene, appearance, whole_pixels(place), rank);
            sprites_drawn.push(DrawnSprite {
                appearance,
                place: request.place,
                request: SpriteRequestIndex(requests.len()),
            });
            requests.push(request);
        }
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
    FlightPicture {
        sprites: sprites_drawn,
        sprite_frame,
    }
}

struct SpriteOffer {
    appearance: Appearance,
    place: Place,
}

fn request(
    scene: &Scene,
    appearance: Appearance,
    at: WholePlace,
    rank: SpriteRank,
) -> SpriteDrawRequest<'_> {
    let row = colour_row(scene.colours, appearance);
    CinematicSpritePolicy::windowed(rank).request(look(&scene.looks, appearance), at, row)
}

fn offered(
    sprites: &FlightSprites,
    program: &VortexProgram,
    kind: FlightSprite,
) -> Option<SpriteOffer> {
    match kind {
        FlightSprite::RushingStars => sprites.rushing_stars.map(|stars| SpriteOffer {
            appearance: Appearance::RushingStars,
            place: stars.place,
        }),
        FlightSprite::Drifting(drifter) => sprites.drifting[drifter].map(|sprite| SpriteOffer {
            appearance: Appearance::Drifting(drifter),
            place: sprite.place,
        }),
        FlightSprite::Vortex => {
            let vortex = sprites.vortex?;
            let &look = program.showing(vortex.cursor?)?;
            Some(SpriteOffer {
                appearance: Appearance::Vortex(look),
                place: vortex.motion.place,
            })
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
