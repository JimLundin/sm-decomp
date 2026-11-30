#![cfg(not(doctest))]

mod ahead;
mod body;
mod cannon;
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
