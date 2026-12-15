use crate::pose::Action;
use types::Side;

use crate::appearance::body::BodyContent;
use crate::appearance::dust::{DustArrival, DustClip, DustDrawing, RoomPoint};
use crate::appearance::inputs::Figure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(from = "bool", into = "bool")]
pub enum TouchdownGraphics {
    Held,
    Published,
}

types::stored_choice!(TouchdownGraphics, false => Held, true => Published);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppearanceMoves {
    Held,
    Moved {
        pose_change: Option<Figure>,
        centre: RoomPoint,
        touchdown: TouchdownGraphics,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    Dry,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingAtmosphereCleared(pub Figure);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedAir;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingHalfHeight(pub Figure);

impl AppearanceMoves {
    pub fn dust_drawing(
        self,
        view: RoomPoint,
        clip: DustClip,
        content: &impl BodyContent,
    ) -> Result<DustDrawing, MissingHalfHeight> {
        let Self::Moved {
            pose_change,
            centre,
            touchdown,
        } = self
        else {
            return Ok(DustDrawing::Skipped);
        };
        let wall_jump = pose_change.filter(|figure| figure.pose.action == Action::WallJumping);
        let arrival = match wall_jump {
            Some(figure) => DustArrival::WallJump {
                facing: Side::of(figure.pose.facing),
                centre,
                half_height: content
                    .half_height(&figure)
                    .ok_or(MissingHalfHeight(figure))?,
            },
            None if touchdown == TouchdownGraphics::Published => DustArrival::DryTouchdown,
            None => DustArrival::None,
        };
        Ok(DustDrawing::Fresh {
            arrival,
            view,
            clip,
        })
    }

    pub const fn landing_atmosphere(
        self,
        air: Air,
        figure_after: Figure,
    ) -> Result<Option<LandingAtmosphereCleared>, UnsupportedAir> {
        let Self::Moved {
            touchdown: TouchdownGraphics::Published,
            ..
        } = self
        else {
            return Ok(None);
        };
        match air {
            Air::Dry => Ok(Some(LandingAtmosphereCleared(figure_after))),
            Air::Other => Err(UnsupportedAir),
        }
    }
}
