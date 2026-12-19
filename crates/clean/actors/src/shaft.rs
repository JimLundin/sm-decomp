pub mod lights;
pub mod look;
pub mod overlay;
pub mod pad;
pub mod picture;
pub mod rotation;

use crate::clock::{ActorClock, Participation};
use crate::shaft::picture::{
    Displacement, DrawView, FigureId, FigureRequest, PreScrollView, RoomPoint, ShaftPictureOrder,
};
use crate::slots::Slot;

const OVERLAY_RIGHT: i32 = 256;
const OVERLAY_TOP: i16 = -8;
const OVERLAY_BOTTOM: i16 = 248;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftActor {
    Overlay {
        centre: RoomPoint,
        radius: u16,
    },
    Vent {
        slot: Slot,
        mount: RoomPoint,
        offset: Displacement,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct ActorDrawVisit {
    actor: ShaftActor,
    figure: FigureId,
}

impl ActorDrawVisit {
    #[must_use]
    pub fn schedule(
        participation: Participation,
        shown: Option<(ShaftActor, FigureId)>,
        view: PreScrollView,
    ) -> Option<Self> {
        let (actor, figure) = shown?;
        if participation == Participation::Skipped {
            return None;
        }
        if let ShaftActor::Overlay { centre, radius } = actor
            && !overlay_in_view(centre, radius, view)
        {
            return None;
        }
        Some(Self { actor, figure })
    }

    #[must_use]
    pub fn draw(self, clock: &mut ActorClock, view: DrawView) -> Option<FigureRequest> {
        let shift = Displacement {
            dx: clock.spend_shake(),
            dy: 0,
        };
        let (origin, order) = match self.actor {
            ShaftActor::Overlay { centre, .. } => (
                centre.relative_to(view.0).shifted(shift),
                ShaftPictureOrder::Overlay,
            ),
            ShaftActor::Vent {
                slot,
                mount,
                offset,
            } => (
                mount.relative_to(view.0).shifted(offset).shifted(shift),
                ShaftPictureOrder::Vent(slot),
            ),
        };
        if matches!(order, ShaftPictureOrder::Vent(_)) && !origin.in_picture_window() {
            return None;
        }
        Some(FigureRequest {
            figure: self.figure,
            origin,
            order,
        })
    }
}

fn overlay_in_view(centre: RoomPoint, radius: u16, view: PreScrollView) -> bool {
    let relative = centre.relative_to(view.0);
    let radius = i32::from(radius);
    (radius.saturating_neg()..=OVERLAY_RIGHT.saturating_add(radius))
        .contains(&i32::from(relative.x))
        && (OVERLAY_TOP..=OVERLAY_BOTTOM).contains(&relative.y)
}
