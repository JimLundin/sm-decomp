use serde::{Deserialize, Serialize};

use crate::ceres::actors::ActorPosition;
use crate::ceres::picture::{
    Displacement, DrawView, FigureId, FigureRequest, PreScrollView, RoomPoint, ShaftPictureOrder,
};

const SHAKE_REFRESH: u16 = 2;
const SHAKE_PERIOD: u16 = 4;
const SHAKE_LEFT_PHASE: u16 = 2;
const OVERLAY_RIGHT: i32 = 256;
const OVERLAY_TOP: i16 = -8;
const OVERLAY_BOTTOM: i16 = 248;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Participation {
    Ran,
    Skipped,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActorClock {
    pub count: u16,
    pub shake: u16,
}

impl ActorClock {
    pub fn advance(&mut self, participation: Participation) {
        if participation == Participation::Ran {
            self.count = self.count.wrapping_add(1);
        }
    }

    pub fn refresh(&mut self, participation: Participation) {
        if participation == Participation::Ran {
            self.shake = SHAKE_REFRESH;
        }
    }

    const fn spend_shake(&mut self) -> i16 {
        if self.shake == 0 {
            return 0;
        }
        self.shake = self.shake.saturating_sub(1);
        if self.count % SHAKE_PERIOD < SHAKE_LEFT_PHASE {
            1
        } else {
            -1
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftActor {
    Overlay {
        centre: RoomPoint,
        radius: u16,
    },
    Vent {
        position: ActorPosition,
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
                position,
                mount,
                offset,
            } => (
                mount.relative_to(view.0).shifted(offset).shifted(shift),
                ShaftPictureOrder::Vent(position),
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
