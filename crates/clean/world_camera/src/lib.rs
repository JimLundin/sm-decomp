#![cfg(not(doctest))]
//! The camera model, built from its behaviour spec alone: the screen's view following Samus.
//!
//! A follow camera with a lead (Spec: FollowingHer, LeadingHer, AimingHeight). On each axis
//! where Samus's pixel part changed, the view moves towards its aim (her position less the lead
//! across and the aim height down) as fast as she moved plus a pixel. If that aim is the view's
//! own pixel, the view stays unchanged, subpixel included, without settling. When her pixel
//! part did not change on an axis, that axis settles instead, unless time is stopped
//! (Spec: Settling, TimeStopped).
//!
//! Following pushes a view entering a closed screen towards its edge, backing off against her
//! move by 2 px per frame in the reference profile, or 1 when the move carried a subpixel.
//! A settling view may partly show a closed screen while easing out (Spec: ClosedScreens).
//! Room-edge corrections apply in the direction of following; settling first brings the view
//! into the room. Subsequent screen corrections can take it outside again, as ScreensRunOn
//! permits. A view another domain left outside returns according to the directional rules:
//! at once (sometimes to the far edge), or a few pixels per frame (Spec: RoomEdges).
//!
//! A caller builds a `Room` from its run of screens, each the shared `types::ScreenKind`,
//! and its size across and down, places a
//! `Camera` with `Camera::initialise` for fresh Samus or `Camera::restore` for retained state,
//! and steps it once an ordinary following frame with `Camera::step`, reading
//! `Camera::position`. A frame it doesn't follow on which a room is built changes the lead
//! setting with `Camera::change_lead`. `Rules::REFERENCE` is the original's tuning; `CATALOGUE` names every
//! behaviour.
#![expect(
    clippy::doc_markdown,
    reason = "the docs name a spec entry in plain words, as Spec: Name, and keep backticks for \
              Rust items"
)]
#![expect(
    clippy::redundant_pub_crate,
    reason = "an item only the crate's other modules use is marked pub(crate), so the crate's \
              public interface is only what lib.rs exports"
)]

mod axis;
mod catalogue;
mod follow;
mod input;
mod room;
mod rules;

pub use catalogue::{Behaviour, BehaviourId, CATALOGUE};
pub use input::{
    Frame, LeadChanges, LeadSetting, Motion, MotionOutputs, Reading, Samus, TurnsRound,
};
pub use room::{Heights, Room, RoomError};
pub use rules::{Leads, Rules};

use axis::{Axis, Line};
use core::num;
use follow::{aim, distance};
use types::{Fixed, Pair, Parts, Position, VerticalFraction, fixed};

/// The view's top-left corner, distinct from the remembered centre (Spec: RoomEdges).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ViewPosition(pub Pair<Fixed>);

/// Where the camera last saw her, not the view's position (Spec: Remembering).
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct RememberedPosition(pub Position);

/// Persistent camera state: the five quantities the spec says it remembers.
///
/// They are the view, the remembered centre, the next shot's retained height fraction, the lead
/// setting and how it last read her (Spec: Remembering, RememberedHeightFraction,
/// TheLeadSetting, HeldFrames).
///
/// It can be checkpointed with serde; all five are saved, and restored without fresh
/// initialisation.
///
/// A frame supplies the rest (Spec: §1.3, `Frame`): her position and facing, whether her motion
/// runs and its outputs when it does (the y a placement put her at, if any, the skid, the
/// moonwalk, the push, the leap and whether she rises), the room, what changes the lead setting
/// and whether time is stopped.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Camera {
    /// The view's top-left corner in the room.
    position: Pair<Fixed>,
    /// Where it last saw her (Spec: Remembering).
    seen: Position,
    /// The receipt weapons read, independent of view motion (Spec: RememberedHeightFraction).
    vertical_fraction: VerticalFraction,
    /// The lead setting, which the follow across aims with (Spec: TheLeadSetting, LeadingHer).
    lead: LeadSetting,
    /// How it read her on the last frame her motion ran (Spec: HeldFrames).
    last_read: Reading,
}

impl Camera {
    /// Restore all persistent state at any allowed values (Spec: RememberedHeightFraction, Remembering,
    /// TheLeadSetting, HeldFrames). Restoring or placing positions does not
    /// initialise the receipt.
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

    /// Fresh Samus initialisation: the receipt starts at zero, the lead setting at `Ahead`, and
    /// how it last read her at neither going backwards nor rising (Spec:
    /// RememberedHeightFraction, TheLeadSetting, HeldFrames). This is not ordinary view placement.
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

    /// Place the view without ordinary following, retaining the remembered centre, the receipt,
    /// the lead setting and how it last read her (Spec: RememberedHeightFraction, HeldFrames). Other
    /// domains decide their own view movement.
    #[must_use]
    pub const fn with_view(mut self, view: ViewPosition) -> Self {
        self.position = view.0;
        self
    }

    /// Replace the remembered centre without initialising the receipt (Spec: Remembering,
    /// RememberedHeightFraction).
    #[must_use]
    pub const fn with_remembered(mut self, remembered: RememberedPosition) -> Self {
        self.seen = remembered.0;
        self
    }

    /// The camera after a frame's changes to the lead setting (Spec: TheLeadSetting): `Ahead`
    /// when a room is built, a boss's lead when one sets it, the building first. A frame the
    /// camera doesn't follow, as the door's passage that builds a room, calls this alone; `step`
    /// calls it before it follows.
    #[must_use]
    pub fn change_lead(mut self, changes: LeadChanges) -> Self {
        self.lead = changes.applied(self.lead);
        self
    }

    /// The typed receipt available to the next shot; reading it does not clear it
    /// (Spec: RememberedHeightFraction). A frame omitting `step` retains it.
    #[must_use]
    pub const fn vertical_fraction(&self) -> VerticalFraction {
        self.vertical_fraction
    }

    /// The view's top-left corner in the room: where the room is drawn on the screen.
    #[must_use]
    pub const fn position(&self) -> Pair<Fixed> {
        self.position
    }

    /// Where it last saw her, which its next move is measured from (Spec: Remembering).
    #[must_use]
    pub const fn seen(&self) -> Position {
        self.seen
    }

    /// The lead setting (Spec: TheLeadSetting).
    #[must_use]
    pub const fn lead(&self) -> LeadSetting {
        self.lead
    }

    /// How it read her on the last frame her motion ran (Spec: HeldFrames).
    #[must_use]
    pub const fn last_read(&self) -> Reading {
        self.last_read
    }

    /// The camera after one frame of following her.
    #[must_use]
    pub fn step(self, rules: &Rules, frame: &Frame) -> Self {
        // Spec: TheLeadSetting. The frame's changes to the lead come before it follows, so
        // the frame's aim already uses a lead a boss sets.
        let camera = self.change_lead(frame.lead);
        let her = frame.samus.position;
        let motion = frame.samus.motion;
        // Spec: HeldFrames. On a frame her motion runs it reads her from its outputs; on a held
        // frame, as it last read her, with nothing placing her.
        let reading = motion.reading(camera.last_read);
        // Spec: Remembering. Before it follows, a placement replaces the pixel part of where it
        // last saw her down with the placed y's, its subpixel part kept.
        let seen = Pair {
            y: motion.placed().map_or(camera.seen.y, |placed| {
                fixed(num::Wrapping(placed.0), camera.seen.y.sub())
            }),
            ..camera.seen
        };
        let aim = aim(rules, frame, camera.lead, reading);
        // Spec: §4. Across first, in the row holding the point 128 px below its top edge before it
        // moves down; then down, in the column holding the point 128 px right of its left edge
        // after it moved across.
        let x = Line::new(frame, rules, Axis::Across, seen, camera.position).follow(aim.x);
        let across = Pair {
            x,
            ..camera.position
        };
        let y = Line::new(frame, rules, Axis::Down, seen, across).follow(aim.y);
        // Spec: Remembering. After both axes, where it last saw her becomes her position.
        Self {
            position: Pair { x, y },
            seen: her,
            // Equal pixels use her minus remembered, even for an upward creep. Measure before
            // remembering her current centre, without the extra following speed; wrapping borrow
            // leaves the fractional receipt unchanged by room limits or stopped time.
            vertical_fraction: VerticalFraction(distance(her.y, seen.y).sub()),
            lead: camera.lead,
            // Spec: HeldFrames. What it read is remembered; on a held frame that is what it last
            // read, which so stays.
            last_read: reading,
        }
    }
}
