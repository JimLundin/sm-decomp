use crate::production::blackout;
use crate::production::hud::CountdownFigures;
use crate::production::played::room_video::ShaftOverlay;
use crate::production::played::samus_picture::BodyDraws;
use crate::production::played::shaft::{dust, vent};
use crate::production::played::{Content, Fault};
use crate::state::video::NmiBatch;
use actors::ceres::picture::{FigureRequest, ScreenPoint, ShaftContribution, ShaftPictureOrder};
use actors::ceres::{PuffFigure, VentFacing};
use hud::CountdownPicture;
use types::Pair;

/// Selects the destination for sampled shaft sprite and platform requests.
#[derive(Clone, Copy)]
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
    Body(BodyDraws),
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
            ShaftSprite::Countdown(picture) => {
                let (count, timer) = CountdownFigures::new(&content.clock_figures)
                    .map_err(|_| Fault::Hud)?
                    .sprites(picture)
                    .ok_or(Fault::Hud)?;
                batch.draw_counted(count, &timer).map_err(Fault::Sprites)?;
            }
            ShaftSprite::Effect(figure) => effects.draw(batch, figure)?,
            ShaftSprite::Overlay(origin) => ShaftOverlay::draw(batch, art, point(origin))?,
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
            ShaftSprite::Body(body) => body.write(batch)?,
            ShaftSprite::Vent(facing, figure, origin) => {
                vent::append(batch, vent_art, (facing, figure), point(origin))
                    .map_err(Fault::Sprites)?;
            }
        }
    }
    Ok(())
}

pub const fn tilt(
    direction: rooms::shaft_entry::state::RotationDirection,
) -> actors::ceres::TiltDirection {
    use actors::ceres::TiltDirection;
    use rooms::shaft_entry::state::RotationDirection as Rotation;
    match direction {
        Rotation::Clockwise => TiltDirection::Forward,
        Rotation::Counterclockwise => TiltDirection::Backward,
    }
}

pub const fn direction(
    tilt: actors::ceres::TiltDirection,
) -> rooms::shaft_entry::state::RotationDirection {
    use actors::ceres::TiltDirection;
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
