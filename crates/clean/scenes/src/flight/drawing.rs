use crate::flight::state::{
    Drifter, FlightSprite, FlightSprites, Place, Scene, SpriteColourRows, SpriteLooks, VortexLook,
    VortexProgram, WholePlace, whole_pixels,
};
use render::budget::{self, Placing};
use render::sprite::{
    SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrame,
    SpriteFrameOrder, SpriteLayer, SpritePicture, SpriteRank, SpriteRequestIndex, SpriteSpan,
    SpriteWindow, frame,
};

pub const CINEMATIC_SPRITE_WINDOW: SpriteWindow = SpriteWindow {
    rows: SpriteSpan {
        from: -128,
        to: 382,
    },
    columns: None,
};

const STATION_PLACE: u16 = 2;
const SMALL_ASTEROIDS_PLACE: u16 = 3;
const VORTEX_PLACE: u16 = 4;
const DISTANT_STARS_PLACE: u16 = 5;

pub const DRAW_ORDER: [(FlightSprite, SpriteRank); 6] = [
    (FlightSprite::RushingStars, SpriteRank::of::<0>()),
    (
        FlightSprite::Drifting(Drifter::LargeAsteroids),
        SpriteRank::of::<1>(),
    ),
    (
        FlightSprite::Drifting(Drifter::Station),
        SpriteRank::of::<STATION_PLACE>(),
    ),
    (
        FlightSprite::Drifting(Drifter::SmallAsteroids),
        SpriteRank::of::<SMALL_ASTEROIDS_PLACE>(),
    ),
    (FlightSprite::Vortex, SpriteRank::of::<VORTEX_PLACE>()),
    (
        FlightSprite::Drifting(Drifter::DistantStars),
        SpriteRank::of::<DISTANT_STARS_PLACE>(),
    ),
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

struct PlacedSprite {
    appearance: Appearance,
    place: WholePlace,
    rank: SpriteRank,
}

pub fn drawn(
    sprites: &FlightSprites,
    scene: &Scene,
    sprite_budget: budget::Rules,
) -> (Vec<DrawnSprite>, SpriteFrame) {
    let placed: Vec<PlacedSprite> = DRAW_ORDER
        .into_iter()
        .filter_map(|(kind, rank)| {
            placed(sprites, &scene.vortex, kind).map(|(appearance, place)| PlacedSprite {
                appearance,
                place: whole_pixels(place),
                rank,
            })
        })
        .collect();
    let requests: Vec<SpriteDrawRequest<'_>> = placed
        .iter()
        .map(|sprite| SpriteDrawRequest {
            layer: SpriteLayer::SceneObjects,
            rank: sprite.rank,
            figure: look(&scene.looks, sprite.appearance),
            place: sprite.place,
            colours: SpriteColours::Replaced(colour_row(scene.colours, sprite.appearance)),
            art_base: SpritePicture::FIRST,
            placing: Placing::Capped,
            clip: SpriteClip::Parks,
            window: Some(CINEMATIC_SPRITE_WINDOW),
        })
        .collect();
    let sprite_frame = frame(
        sprite_budget,
        &SpriteFrameOrder::ANY_OTHER_SCREEN,
        &requests,
    );
    let shown = placed
        .iter()
        .enumerate()
        .map(|(index, sprite)| DrawnSprite {
            appearance: sprite.appearance,
            place: sprite.place,
            request: SpriteRequestIndex(index),
        })
        .filter(|sprite| !sprite_frame.dropped.contains(&sprite.request))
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
