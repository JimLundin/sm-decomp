//! What her frame's moves bring the dust and the room's atmosphere: a new wall-jumping pose,
//! and a touchdown.

use types::{Action, Side};

use crate::body::BodyContent;
use crate::dust::{DustArrival, DustClip, DustDrawing, RoomPoint};
use crate::inputs::Figure;

/// Spec: `DustArrives`, `TouchdownAtmosphere`. What samus-movement reports of her frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HerMoves {
    /// The pad or a passage holds her: she has no moves this frame.
    Held,
    /// Her frame's moves.
    Moved {
        /// The pose change her frame accepts, if any: the figure she takes.
        pose_change: Option<Figure>,
        /// Her centre in the room as the frame leaves her.
        centre: RoomPoint,
        /// The frame has a touchdown graphics opportunity.
        touchdown: bool,
    },
}

/// Spec: `TouchdownAtmosphere`. The room's air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Air {
    /// Dry air.
    Dry,
    /// Any other atmosphere.
    Other,
}

/// Spec: `TouchdownAtmosphere`. A dry touchdown clears her landing atmosphere, reported with the
/// figure she takes. Clearing it discards the wall-jump dust with the rest of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandingAtmosphereCleared(pub Figure);

/// Spec: `TouchdownAtmosphere`. A touchdown in air other than dry, which the model doesn't
/// decide: reported at the touchdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnsupportedAir;

/// Spec: `DustArrives`. The wall-jumping figure whose vertical half-size the body content lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingHalfHeight(pub Figure);

impl HerMoves {
    /// Spec: `DustArrives`. The dust drawing her moves bring a fresh ordinary drawing, with the
    /// scrolled `view` and the dust `clip`. A pose change to a wall-jumping pose arrives as a wall
    /// jump with that pose's facing, her centre and that pose's vertical half-size from her body
    /// content, whatever the touchdown: it raises the dust ahead of a touchdown that frame. Else a
    /// touchdown graphics opportunity arrives as a dry touchdown, and else nothing arrives. With
    /// no moves, the dust is kept as it was with no placement, as on a cut with no new drawing.
    ///
    /// # Errors
    ///
    /// `MissingHalfHeight` with the wall-jumping figure, where `content` lacks its half-size.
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
            None if touchdown => DustArrival::DryTouchdown,
            None => DustArrival::None,
        };
        Ok(DustDrawing::Fresh {
            arrival,
            view,
            clip,
        })
    }

    /// Spec: `TouchdownAtmosphere`. A touchdown graphics opportunity in a dry room clears her
    /// landing atmosphere, reported with `figure_after`, the figure she takes that frame; with
    /// no touchdown, nothing is reported.
    ///
    /// # Errors
    ///
    /// `UnsupportedAir` for a touchdown in any other air.
    pub const fn landing_atmosphere(
        self,
        air: Air,
        figure_after: Figure,
    ) -> Result<Option<LandingAtmosphereCleared>, UnsupportedAir> {
        let Self::Moved {
            touchdown: true, ..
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
