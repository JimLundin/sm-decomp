use crate::production::blackout;
use crate::production::hud::countdown_art;
use crate::production::played::shaft::dust;
use crate::production::played::{Content, Fault};
use crate::production::sprite_budget::Refusal;
use crate::state::video::NmiBatch;
use actors::shaft::picture::{FigureRequest, ShaftContribution, ShaftPictureOrder};

use data::assets::shaft::Shaft;
use hud::{CountdownContribution, CountdownPicture, CountdownRefusal};
use player::appearance::{BodyDraw, DustPlacement};
use render::OwnerSets;
use render::budget::{Placing, Rules};
use render::sprite::{
    SpriteActorDepth, SpriteColours, SpriteContributionRefused, SpriteDrawRequest,
    SpriteFrameInputs, SpriteLayer,
};
use types::Pair;

#[derive(Clone, Copy, Debug)]
pub enum ShaftPictureSink {
    Encode,
    Discard,
}

impl ShaftPictureSink {
    pub(crate) fn write(self, encode: impl FnOnce() -> Result<(), Fault>) -> Result<(), Fault> {
        match self {
            Self::Encode => encode(),
            Self::Discard => Ok(()),
        }
    }
}

pub(crate) type ShaftDraw = ShaftContribution<ShaftSprite, u8>;

pub(crate) enum ShaftSprite {
    Countdown(CountdownPicture),
    Effect(FigureRequest),
    Overlay(FigureRequest),
    Dust(DustPlacement),
    Standing(blackout::StandingFrame),
    Body(Vec<BodyDraw>),
    Vent(SpriteDrawRequest),
}

pub(crate) const fn countdown_draw(picture: CountdownPicture) -> Option<ShaftDraw> {
    let CountdownPicture::Shown { .. } = picture else {
        return None;
    };
    Some(ShaftContribution::Sprite {
        order: ShaftPictureOrder::Countdown,
        draw: ShaftSprite::Countdown(picture),
    })
}

pub(crate) const fn dust_draw(dust: DustPlacement) -> Option<ShaftDraw> {
    match dust {
        DustPlacement::None => None,
        DustPlacement::HorizontalOnly { left } => Some(ShaftContribution::HorizontalDust(left)),
        DustPlacement::SmallSprite { .. } => Some(ShaftContribution::Sprite {
            order: ShaftPictureOrder::Dust,
            draw: ShaftSprite::Dust(dust),
        }),
    }
}

pub(crate) fn encode(
    batch: &mut NmiBatch,
    draws: Vec<ShaftDraw>,
    content: &Content,
    sets: &OwnerSets,
) -> Result<(), Fault> {
    let art = ShaftEncoding {
        shaft: &content.graphics.as_ref().ok_or(Fault::Escape)?.shaft,
        effects: content.shaft_burst_art.as_ref().ok_or(Fault::Escape)?,
        content,
        sets,
    };
    for draw in draws {
        let sprite = match draw {
            ShaftContribution::Sprite {
                draw: sprite_draw, ..
            } => sprite_draw,
            ShaftContribution::HorizontalDust(left) => {
                ShaftSprite::Dust(DustPlacement::HorizontalOnly { left })
            }
        };
        encode_sprite(batch, sprite, &art)?;
    }
    Ok(())
}

struct ShaftEncoding<'a> {
    shaft: &'a Shaft,
    effects: &'a crate::production::played::shaft::BurstArt,
    content: &'a Content,
    sets: &'a OwnerSets,
}

fn encode_sprite(
    batch: &mut NmiBatch,
    sprite: ShaftSprite,
    encoding: &ShaftEncoding<'_>,
) -> Result<(), Fault> {
    let ShaftEncoding {
        effects,
        content,
        sets,
        ..
    } = encoding;
    match sprite {
        ShaftSprite::Countdown(picture) => {
            countdown(batch, picture, &content.clock_figures, sets)?;
        }
        ShaftSprite::Effect(figure) => effects.draw(batch, figure)?,
        ShaftSprite::Overlay(figure) => append_overlay(batch, figure, encoding)?,
        ShaftSprite::Dust(dust) => {
            dust::append(batch, dust, content.jump_dust_art.as_ref())?;
        }
        ShaftSprite::Standing(standing) => {
            let body = content
                .standing
                .as_ref()
                .ok_or(Fault::StandingPicture(blackout::Fault::StandingArt))?;
            blackout::body::prepare(batch, standing, body).map_err(Fault::StandingPicture)?;
        }
        ShaftSprite::Body(body) => batch.append_body(&body).map_err(Fault::Sprites)?,
        ShaftSprite::Vent(request) => batch
            .append_sprite_request(sets, &request)
            .map_err(Fault::Sprites)?,
    }
    Ok(())
}

fn append_overlay(
    batch: &mut NmiBatch,
    figure: FigureRequest,
    ShaftEncoding {
        shaft,
        content,
        sets,
        ..
    }: &ShaftEncoding<'_>,
) -> Result<(), Fault> {
    let request = overlay(
        shaft,
        figure,
        content.depths.overlay,
        content.ceres_colours.owners,
    )
    .map_err(Fault::Sprites)?;
    batch
        .append_sprite_request(sets, &request)
        .map_err(Fault::Sprites)
}

fn overlay(
    art: &Shaft,
    draw: FigureRequest,
    depth: SpriteActorDepth,
    owners: actors::colour::PaletteOwners,
) -> Result<SpriteDrawRequest, Refusal> {
    let figure = art.overlay_figure(draw.figure).ok_or(Refusal::Pieces)?;
    let at = draw.origin;
    let layer = SpriteLayer::Actors(depth);
    Ok(SpriteDrawRequest {
        colours: SpriteColours::Owner(owners.of(actors::population::stage::DoorOwner::Doors)),
        ..SpriteDrawRequest::unclipped(
            layer,
            figure.clone(),
            Pair { x: at.x, y: at.y },
            Placing::Wrapping,
        )
    })
}

fn countdown(
    batch: &mut NmiBatch,
    picture: CountdownPicture,
    art: &data::assets::countdown::Figures,
    sets: &OwnerSets,
) -> Result<(), Fault> {
    let planned = picture
        .sprite_contribution(
            || countdown_art(art),
            SpriteFrameInputs {
                rules: Rules::REFERENCE,
                sets,
            },
            batch.sprites,
        )
        .map_err(|fault| match fault {
            CountdownRefusal::Art(_) => Fault::Hud,
            CountdownRefusal::TooManyPieces => Fault::Sprites(Refusal::Pieces),
            CountdownRefusal::Budget(SpriteContributionRefused::NoOwnerSet(owner)) => {
                Fault::Sprites(Refusal::NoOwnerSet(owner))
            }
            CountdownRefusal::Budget(_) => Fault::Sprites(Refusal::PastTheReach),
        })?;
    let CountdownContribution::Placed(placed) = planned else {
        return Err(Fault::Hud);
    };
    batch.append_sprite_writes(&placed).map_err(Fault::Sprites)
}

pub(crate) const fn tilt(
    direction: rooms::shaft_entry::state::RotationDirection,
) -> actors::shaft::rotation::TiltDirection {
    use actors::shaft::rotation::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection;
    match direction {
        RotationDirection::Clockwise => TiltDirection::Forward,
        RotationDirection::Counterclockwise => TiltDirection::Backward,
    }
}

pub(crate) const fn direction(
    tilt: actors::shaft::rotation::TiltDirection,
) -> rooms::shaft_entry::state::RotationDirection {
    use actors::shaft::rotation::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection;
    match tilt {
        TiltDirection::Forward => RotationDirection::Clockwise,
        TiltDirection::Backward => RotationDirection::Counterclockwise,
    }
}

#[cfg(test)]
mod tests;
