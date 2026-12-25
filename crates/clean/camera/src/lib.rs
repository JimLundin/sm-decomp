#![cfg(not(doctest))]
mod axis;
mod exposure;
mod follow;
mod input;
mod room;
mod rules;
mod view;

pub use exposure::{ExposureState, ExposureTurn, HorizontalTravel};
pub use input::{
    Ascent, CameraTime, Frame, LeadChanges, LeadSetting, Motion, MotionOutputs, PlacementY,
    Reading, RoomBuild, Samus, Travel, TurnsRound, motion_reading,
};
pub use room::{Heights, Room, RoomError};
pub use rules::{Leads, Rules};
pub use view::ViewPosition;

use axis::ViewLine;
use core::num;
use follow::{aim, distance};
use types::{Fixed, Pair, Parts, Position, Px, fixed};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct RememberedPosition(pub Position);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct VerticalFraction(pub u16);

impl VerticalFraction {
    pub const ZERO: Self = Self(0);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    position: Pair<Fixed>,
    seen: Position,
    vertical_fraction: VerticalFraction,
    lead: LeadSetting,
    last_read: Reading,
}

impl Camera {
    #[must_use]
    pub fn restore(
        ViewPosition(position): ViewPosition,
        RememberedPosition(seen): RememberedPosition,
        vertical_fraction: VerticalFraction,
        lead: LeadSetting,
    ) -> Self {
        Self {
            position,
            seen,
            vertical_fraction,
            lead,
            last_read: Reading::default(),
        }
    }

    #[must_use]
    pub fn initialise(view: ViewPosition, remembered: RememberedPosition) -> Self {
        Self::restore(
            view,
            remembered,
            VerticalFraction::ZERO,
            LeadSetting::default(),
        )
    }

    #[must_use]
    pub const fn with_reading(self, reading: Reading) -> Self {
        Self {
            last_read: reading,
            ..self
        }
    }

    #[must_use]
    pub const fn with_view(self, ViewPosition(position): ViewPosition) -> Self {
        Self { position, ..self }
    }

    #[must_use]
    pub const fn with_remembered(self, RememberedPosition(seen): RememberedPosition) -> Self {
        Self { seen, ..self }
    }

    #[must_use]
    pub fn passed(self, ViewPosition(position): ViewPosition, seen: Pair<Px>) -> Self {
        let previous = self.seen;
        Self {
            position,
            seen: Pair {
                x: fixed(seen.x, previous.x.sub()),
                y: fixed(seen.y, previous.y.sub()),
            },
            ..self
        }
    }

    #[must_use]
    pub fn change_lead(self, changes: LeadChanges) -> Self {
        Self {
            lead: changes.applied(self.lead),
            ..self
        }
    }

    #[must_use]
    pub const fn vertical_fraction(&self) -> VerticalFraction {
        self.vertical_fraction
    }

    #[must_use]
    pub const fn position(&self) -> Pair<Fixed> {
        self.position
    }

    #[must_use]
    pub const fn seen(&self) -> Position {
        self.seen
    }

    #[must_use]
    pub const fn lead(&self) -> LeadSetting {
        self.lead
    }

    #[must_use]
    pub const fn last_read(&self) -> Reading {
        self.last_read
    }

    #[must_use]
    pub fn step(self, rules: &Rules, frame: &Frame) -> Self {
        let lead = frame.lead.applied(self.lead);
        let her = frame.samus.position;
        let motion = frame.samus.motion;
        let reading = motion.reading(self.last_read);
        let seen_y = match motion.placed() {
            Some(placed) => fixed(num::Wrapping(placed.0), self.seen.y.sub()),
            None => self.seen.y,
        };
        let seen = Pair {
            x: self.seen.x,
            y: seen_y,
        };
        let aim = aim(rules, frame, lead, reading);
        let x = ViewLine::across(self.position, aim.x).follow(frame, rules, seen);
        let y = ViewLine::down(
            Pair {
                x,
                y: self.position.y,
            },
            aim.y,
        )
        .follow(frame, rules, seen);
        Self {
            position: Pair { x, y },
            vertical_fraction: VerticalFraction(distance(her.y, seen_y).sub()),
            seen: her,
            lead,
            last_read: reading,
        }
    }
}
