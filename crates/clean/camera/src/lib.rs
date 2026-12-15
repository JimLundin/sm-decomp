#![cfg(not(doctest))]
#![expect(
    clippy::redundant_pub_crate,
    reason = "an item only the crate's other modules use is marked pub(crate), so the crate's public interface is only what lib.rs exports"
)]

mod axis;
mod follow;
mod input;
mod room;
mod rules;

pub use input::{
    Frame, LeadChanges, LeadSetting, Motion, MotionOutputs, PlacementY, Reading, Samus, TurnsRound,
};
pub use room::{Heights, Room, RoomError};
pub use rules::{Leads, Rules};

use axis::{Axis, Line};
use core::num;
use follow::{aim, distance};
use types::{Fixed, Pair, Parts, Position, Px, fixed};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ViewPosition(pub Pair<Fixed>);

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
    pub const fn restore(
        view: ViewPosition,
        remembered: RememberedPosition,
        vertical_fraction: VerticalFraction,
        lead: LeadSetting,
        last_read: Reading,
    ) -> Self {
        Self {
            position: view.0,
            seen: remembered.0,
            vertical_fraction,
            lead,
            last_read,
        }
    }

    #[must_use]
    pub fn initialise(view: ViewPosition, remembered: RememberedPosition) -> Self {
        Self::restore(
            view,
            remembered,
            VerticalFraction::ZERO,
            LeadSetting::default(),
            Reading::default(),
        )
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
        // Spec: TheLeadSetting.
        let camera = self.change_lead(frame.lead);
        let her = frame.samus.position;
        let motion = frame.samus.motion;
        let reading = motion.reading(camera.last_read);
        let seen = match motion.placed() {
            Some(placed) => Pair {
                y: fixed(num::Wrapping(placed.0), camera.seen.y.sub()),
                ..camera.seen
            },
            None => camera.seen,
        };
        let aim = aim(rules, frame, camera.lead, reading);
        let x = Line::new(frame, rules, Axis::Across, seen, camera.position).follow(aim.x);
        let across = Pair {
            x,
            ..camera.position
        };
        let y = Line::new(frame, rules, Axis::Down, seen, across).follow(aim.y);
        Self {
            position: Pair { x, y },
            seen: her,
            vertical_fraction: VerticalFraction(distance(her.y, seen.y).sub()),
            lead: camera.lead,
            last_read: reading,
        }
    }
}
