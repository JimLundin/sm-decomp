use crate::production::blackout;
use crate::production::hud::countdown_art;
use crate::production::played::shaft::{dust, vent};
use crate::production::played::{Content, Fault};
use crate::production::sprite_budget::Refusal;
use crate::state::video::NmiBatch;
use actors::shaft::picture::{FigureRequest, ScreenPoint, ShaftContribution, ShaftPictureOrder};
use actors::vent::puff::{PuffFigure, VentFacing};
use data::assets::shaft::{OVERLAY_COLOUR_ROW, Shaft};
use hud::{CountdownContribution, CountdownPicture, CountdownRefusal};
use player::appearance::BodyDraw;
use render::budget::{Placing, Rules};
use render::sprite::{self, SpriteColours, SpriteDrawRequest, SpriteFrameOrder, SpriteLayer};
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

pub type ShaftDraw = ShaftContribution<ShaftSprite, u8>;

pub enum ShaftSprite {
    Countdown(CountdownPicture),
    Effect(FigureRequest),
    Overlay(ScreenPoint),
    Dust(dust::Placement),
    Standing(blackout::StandingFrame),
    Body(Vec<BodyDraw>),
    Vent(VentFacing, PuffFigure, ScreenPoint),
}

pub const fn countdown_draw(picture: CountdownPicture) -> Option<ShaftDraw> {
    let CountdownPicture::Shown { .. } = picture else {
        return None;
    };
    Some(ShaftContribution::Sprite {
        order: ShaftPictureOrder::Countdown,
        draw: ShaftSprite::Countdown(picture),
    })
}

pub const fn dust_draw(dust: dust::Placement) -> Option<ShaftDraw> {
    use dust::Placement;
    match dust {
        Placement::None => None,
        Placement::HorizontalOnly { left } => Some(ShaftContribution::HorizontalDust(left)),
        Placement::SmallSprite { .. } => Some(ShaftContribution::Sprite {
            order: ShaftPictureOrder::Dust,
            draw: ShaftSprite::Dust(dust),
        }),
    }
}

pub fn encode(batch: &mut NmiBatch, draws: Vec<ShaftDraw>, content: &Content) -> Result<(), Fault> {
    let art = &content.graphics.as_deref().ok_or(Fault::Escape)?.shaft;
    let vent_art = content.shaft_vent_art.as_ref().ok_or(Fault::Escape)?;
    let effects = content.shaft_burst_art.as_ref().ok_or(Fault::Escape)?;
    let point = |origin: ScreenPoint| Pair {
        x: i32::from(origin.x),
        y: i32::from(origin.y),
    };
    for draw in draws {
        let draw = match draw {
            ShaftContribution::Sprite { draw, .. } => draw,
            ShaftContribution::HorizontalDust(left) => {
                dust::append(
                    batch,
                    dust::Placement::HorizontalOnly { left },
                    content.wall_jump_dust_art.as_ref(),
                )?;
                continue;
            }
        };
        match draw {
            ShaftSprite::Countdown(picture) => countdown(batch, picture, &content.clock_figures)?,
            ShaftSprite::Effect(figure) => effects.draw(batch, figure)?,
            ShaftSprite::Overlay(origin) => overlay(batch, art, origin).map_err(Fault::Sprites)?,
            ShaftSprite::Dust(dust) => {
                dust::append(batch, dust, content.wall_jump_dust_art.as_ref())?;
            }
            ShaftSprite::Standing(standing) => {
                let body = content
                    .standing
                    .as_ref()
                    .ok_or(Fault::StandingPicture(blackout::Fault::StandingArt))?;
                blackout::body::prepare(batch, standing, body).map_err(Fault::StandingPicture)?;
            }
            ShaftSprite::Body(body) => batch.append_body(&body).map_err(Fault::Sprites)?,
            ShaftSprite::Vent(facing, figure, origin) => {
                vent::append(batch, vent_art, (facing, figure), point(origin))
                    .map_err(Fault::Sprites)?;
            }
        }
    }
    Ok(())
}

fn overlay(batch: &mut NmiBatch, art: &Shaft, at: ScreenPoint) -> Result<(), Refusal> {
    let figure = art.figure.wrapping_figure().ok_or(Refusal::Pieces)?;
    let layer = SpriteLayer::ActorsDuringTurns;
    let request = SpriteDrawRequest {
        colours: SpriteColours::Replaced(OVERLAY_COLOUR_ROW),
        ..SpriteDrawRequest::unclipped(layer, &figure, Pair { x: at.x, y: at.y }, Placing::Wrapping)
    };
    let placed = sprite::contribution(
        Rules::REFERENCE,
        &SpriteFrameOrder::only(layer),
        batch.sprites,
        &[request],
    )
    .map_err(|_| Refusal::PastTheReach)?;
    batch.append_sprite_writes(&placed)
}

fn countdown(
    batch: &mut NmiBatch,
    picture: CountdownPicture,
    art: &data::assets::countdown::Figures,
) -> Result<(), Fault> {
    let planned = picture
        .sprite_contribution(|| countdown_art(art), Rules::REFERENCE, batch.sprites)
        .map_err(|fault| match fault {
            CountdownRefusal::Art(_) => Fault::Hud,
            CountdownRefusal::TooManyPieces => Fault::Sprites(Refusal::Pieces),
            CountdownRefusal::Budget(_) => Fault::Sprites(Refusal::PastTheReach),
        })?;
    let CountdownContribution::Placed(placed) = planned else {
        return Err(Fault::Hud);
    };
    batch.append_sprite_writes(&placed).map_err(Fault::Sprites)
}

pub const fn tilt(
    direction: rooms::shaft_entry::state::RotationDirection,
) -> actors::shaft::rotation::TiltDirection {
    use actors::shaft::rotation::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection as Rotation;
    match direction {
        Rotation::Clockwise => TiltDirection::Forward,
        Rotation::Counterclockwise => TiltDirection::Backward,
    }
}

pub const fn direction(
    tilt: actors::shaft::rotation::TiltDirection,
) -> rooms::shaft_entry::state::RotationDirection {
    use actors::shaft::rotation::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection;
    match tilt {
        TiltDirection::Forward => RotationDirection::Clockwise,
        TiltDirection::Backward => RotationDirection::Counterclockwise,
    }
}

pub mod saved_direction {
    use rooms::shaft_entry::state::RotationDirection;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, T: Copy + Into<bool>>(
        value: &T,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        (*value).into().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<RotationDirection, D::Error> {
        let reverse = bool::deserialize(deserializer)?;
        Ok(RotationDirection::from(reverse))
    }
}
