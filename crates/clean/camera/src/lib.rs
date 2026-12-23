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

use axis::{Line, ViewLine};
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
        view: ViewPosition,
        remembered: RememberedPosition,
        vertical_fraction: VerticalFraction,
        lead: LeadSetting,
    ) -> Self {
        Self {
            position: view.0,
            seen: remembered.0,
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
    pub const fn with_reading(mut self, reading: Reading) -> Self {
        self.last_read = reading;
        self
    }

    #[must_use]
    pub const fn with_view(mut self, view: ViewPosition) -> Self {
        self.position = view.0;
        self
    }

    #[must_use]
    pub const fn with_remembered(mut self, remembered: RememberedPosition) -> Self {
        self.seen = remembered.0;
        self
    }

    #[must_use]
    pub fn passed(self, view: ViewPosition, seen: Pair<Px>) -> Self {
        let kept = self.seen;
        self.with_view(view)
            .with_remembered(RememberedPosition(Pair {
                x: fixed(seen.x, kept.x.sub()),
                y: fixed(seen.y, kept.y.sub()),
            }))
    }

    #[must_use]
    pub fn change_lead(mut self, changes: LeadChanges) -> Self {
        self.lead = changes.applied(self.lead);
        self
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
        let across = ViewLine::across(self.position);
        let x = Line::new(frame, rules, seen, across).follow(aim.x);
        let down = ViewLine::down(Pair {
            x,
            y: self.position.y,
        });
        let y = Line::new(frame, rules, seen, down).follow(aim.y);
        Self {
            position: Pair { x, y },
            vertical_fraction: VerticalFraction(distance(her.y, seen_y).sub()),
            seen: her,
            lead,
            last_read: reading,
        }
    }
}
