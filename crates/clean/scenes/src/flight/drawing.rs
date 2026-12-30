use crate::CinematicSpritePolicy;
use crate::flight::state::{
    Drifter, FlightSprite, FlightSprites, Place, Scene, VortexLook, WholePlace, whole_pixels,
};
use render::budget;
use render::sprite::{
    SpriteDrawRequest, SpriteFigure, SpriteFrame, SpriteFrameOrder, SpriteRank, SpriteRequestIndex,
    SpriteRequestOutcome, frame,
};
use render::{ActorOwner, ColourOwner, NoOwnerSet, OwnerSets};
use types::program::Program;
use types::program::clip::Clip;

pub const DRAW_ORDER: [FlightSprite; 6] = [
    FlightSprite::RushingStars,
    FlightSprite::Drifting(Drifter::LargeAsteroids),
    FlightSprite::Drifting(Drifter::Station),
    FlightSprite::Drifting(Drifter::SmallAsteroids),
    FlightSprite::Vortex,
    FlightSprite::Drifting(Drifter::DistantStars),
];

impl FlightSprite {
    const fn colour_owner(self) -> ColourOwner {
        ColourOwner::Actor(ActorOwner(match self {
            Self::RushingStars => 0,
            Self::Drifting(Drifter::Station) => 1,
            Self::Drifting(Drifter::SmallAsteroids) => 2,
            Self::Drifting(Drifter::LargeAsteroids) => 3,
            Self::Drifting(Drifter::DistantStars) => 4,
            Self::Vortex => 5,
        }))
    }
}

impl Scene {
    fn sprite_owners(&self) -> OwnerSets {
        let colours = self.colours;
        crate::cinematic_owner_sets([
            colours.rushing_stars,
            colours.drifting[Drifter::Station],
            colours.drifting[Drifter::SmallAsteroids],
            colours.drifting[Drifter::LargeAsteroids],
            colours.drifting[Drifter::DistantStars],
            colours.vortex,
        ])
    }
}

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
) -> Result<FlightPicture, NoOwnerSet> {
    let offers: Vec<RankedOffer> = DRAW_ORDER
        .into_iter()
        .enumerate()
        .map_while(|(index, kind)| ranked_kind(index, kind))
        .filter_map(|ranked| ranked.offer(sprites, &scene.vortex))
        .collect();
    let requests: Vec<SpriteDrawRequest> = offers
        .iter()
        .map(|&ranked| drawn_request(scene, ranked))
        .collect();
    let sprite_frame = frame(
        sprite_budget,
        &scene.sprite_owners(),
        &SpriteFrameOrder::only(CinematicSpritePolicy::LAYER),
        &requests,
    )?;
    let sprites_drawn = offers
        .iter()
        .enumerate()
        .map(|(index, offer)| offer.drawn(SpriteRequestIndex(index)))
        .filter(|sprite| is_admitted(&sprite_frame, sprite))
        .collect();
    Ok(FlightPicture {
        sprites: sprites_drawn,
        sprite_frame,
    })
}

#[derive(Clone, Copy)]
struct RankedOffer {
    rank: SpriteRank,
    offer: SpriteOffer,
}

impl RankedOffer {
    const fn drawn(&self, request: SpriteRequestIndex) -> DrawnSprite {
        DrawnSprite {
            appearance: self.offer.appearance,
            place: whole_pixels(self.offer.place),
            request,
        }
    }
}

fn drawn_request(scene: &Scene, ranked: RankedOffer) -> SpriteDrawRequest {
    request(
        scene,
        ranked.offer.appearance,
        whole_pixels(ranked.offer.place),
        ranked.rank,
    )
}

struct RankedKind {
    rank: SpriteRank,
    kind: FlightSprite,
}

impl RankedKind {
    fn offer(
        self,
        sprites: &FlightSprites,
        program: &Program<Clip<VortexLook>>,
    ) -> Option<RankedOffer> {
        offered(sprites, program, self.kind).map(|offer| RankedOffer {
            rank: self.rank,
            offer,
        })
    }
}

fn ranked_kind(index: usize, kind: FlightSprite) -> Option<RankedKind> {
    let rank = u8::try_from(index).ok().and_then(SpriteRank::new)?;
    Some(RankedKind { rank, kind })
}

fn is_admitted(sprite_frame: &SpriteFrame, sprite: &DrawnSprite) -> bool {
    let SpriteRequestIndex(request) = sprite.request;
    matches!(
        sprite_frame.outcomes.get(request),
        Some(SpriteRequestOutcome::Admitted { .. })
    )
}

#[derive(Clone, Copy)]
struct SpriteOffer {
    appearance: Appearance,
    place: Place,
}

fn request(
    scene: &Scene,
    appearance: Appearance,
    at: WholePlace,
    rank: SpriteRank,
) -> SpriteDrawRequest {
    let (kind, figure): (FlightSprite, &SpriteFigure) = match appearance {
        Appearance::RushingStars => (FlightSprite::RushingStars, &scene.looks.rushing_stars),
        Appearance::Drifting(drifter) => (
            FlightSprite::Drifting(drifter),
            &scene.looks.drifting[drifter],
        ),
        Appearance::Vortex(look) => (FlightSprite::Vortex, &scene.looks.vortex[look]),
    };
    CinematicSpritePolicy::windowed(rank).request(figure.clone(), at, kind.colour_owner())
}

fn offered(
    sprites: &FlightSprites,
    program: &Program<Clip<VortexLook>>,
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

#[cfg(test)]
mod tests;
