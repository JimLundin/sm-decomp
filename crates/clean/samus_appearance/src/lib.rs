#![cfg(not(doctest))]
//! Her appearance State ([`AppearanceState`]) holds all she remembers from one frame to the
//! next: her step and the time left on it, the boost stage and the laps left, her kept action,
//! the cannon selection delay, the visor delay, visor sequence position and charge-glow
//! position, the hurt count, the energy her drawing keeps and the wall-jump puff.
//! [`AppearanceState::initialized`] makes the State she has as Samus is initialized, from her
//! energy then: a caller starts from it, or plays a frame with her initialization from any
//! State, alike.
//!
//! The caller keeps that State from one frame to the next, saving and restoring it as it is,
//! and gives it back to the next frame as [`update`] and drawing left it. The
//! current and target palettes live with their shared owner, beside it, which writes the
//! colours a frame gives her row. Before a frame, the caller may ask the read-ahead,
//! [`Ahead::of`], of that State and the figure she starts the frame in.
//!
//! On a locked elevator room drawing, [`elevator_standing_picture`] reads the current pose's
//! facing and displayed step after admitting the pose, without advancing the frame. Video
//! receives body work to publish separately from any drawing errors.
//!
//! On an ordinary room drawing, [`OrdinaryBodyDraw::body_drawn`] decides whether to submit
//! body placements, independently of the art and tile requests.
//! [`PushTime::at_the_draw`] gives the push time that decision reads. Her body's pieces come
//! from [`BodyDrawing::picture`], and in a passage's shaft drawing from
//! [`PassageDrawing::bodies`], twice. After scrolling, [`HerMoves::dust_drawing`] turns her
//! frame's report into the dust drawing, and [`AppearanceState::draw_wall_jump_dust`] advances
//! the puff and returns the work to submit ahead of Samus in the prepared picture. Video owns
//! publication. [`HerMoves::landing_atmosphere`] reports a dry touchdown's cleared atmosphere.
//!
//! After her frame and before her drawing, [`AppearanceState::reach_elevator`] stands her at the
//! elevator's reach, and in the intro [`AppearanceState::place_standing`] answers a placement
//! standing her facing left. [`DashReport::dash`] gives the frame's dash from samus-movement's
//! reports, and a forced recoil ([`MoveEvent::ForcedRecoil`]) restarts her clip within [`update`].

mod ahead;
mod body;
mod cannon;
mod catalogue;
mod clip;
mod colours;
mod dust;
mod elevator;
mod flicker;
mod hurt;
mod inputs;
mod moves;
mod passage;
mod placement;
mod play;
mod reach;
mod rules;
mod run;
mod sounds;
mod starting;
mod state;
mod touchdown;
mod update;

pub use ahead::Ahead;
pub use body::{
    BodyContent, BodyDraw, BodyDrawing, BodyLook, ChestPiece, MissingLook, RotatingView,
    ScreenPiece, StepPicture,
};
pub use cannon::{CannonDelay, ControlEligibility, ItemControlAnswer, ItemControls, SelectedItem};
pub use catalogue::{Behaviour, BehaviourId, catalogue};
pub use clip::{
    Branch, Clip, Control, Frames, Hold, Instruction, Pace, Paces, ShownFrames, Slowdown, Step,
};
pub use colours::{
    ChargeGlowPosition, ColourEffect, ColourSequences, DryColourOutcome, DryColourReset, HurtCount,
    LiquidLevel, PaletteObservations, PaletteOpportunity, PulseObservations, Reading, RoomColours,
    Unrecognized, VisorDelay, VisorStep,
};
pub use dust::{Dust, DustArrival, DustClip, DustDrawing, DustLook, DustPlacement, RoomPoint};
pub use elevator::{
    ArtDisplacement, BodyHalf, BodyObject, BodyPiece, BodyPlacement, BodyRow, ElevatorArt,
    ElevatorBody, ElevatorDrawing, ElevatorPictureError, ElevatorProjection, ObjectSize,
    ObjectStyle, ScreenPoint, ShaftView, StandingLook, StandingPoseArt, StandingStepArt,
    elevator_standing_picture,
};
pub use flicker::{OrdinaryBodyDraw, ProtectionTime, PushTime};
pub use hurt::{PulseOutcome, Pulsed};
pub use inputs::{
    Activity, AppearanceContent, Charge, Dash, DashReport, Figure, GrappleActivity, Inputs, Liquid,
    MissingClip, MoveEvent, PulseColours, SoundsWaiting, Suit,
};
pub use passage::{PassageBodies, PassageDrawing};
pub use placement::StandingPlacement;
pub use reach::{ElevatorReach, StandingClip};
pub use rules::Rules;
pub use sounds::{GraphicalContact, Sound, SoundOffer, SoundQueue};
pub use state::{Animation, AppearanceState, Laps, LapsLeft, Playhead};
pub use touchdown::{Air, HerMoves, LandingAtmosphereCleared, MissingHalfHeight, UnsupportedAir};
pub use update::{Frame, FrameOutputs, FramePart, update};
