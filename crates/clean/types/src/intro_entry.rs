//! Samus at the start of the intro (samus-intro-entry): the file the intro begins with, the
//! equipment the intro lends and takes back, and her actor from its creation on.
//!
//! A caller carries the State from one frame to the next, saves and restores it at any cut, and
//! may set each part at any value the spec allows.

use enum_map::EnumMap;
use serde::{Deserialize, Serialize};

use crate::options::Settings;
use crate::save_files::{Ammunition, ControlBindings, SelectedWeapon, Supply};
use crate::{
    Bounces, DirectionalTravels, Fixed, Pose, Position, PushFrames, Radius, Side, VerticalSpeed,
};

/// Her shot slots. The spec's vectors list five, each with its retained fractions.
pub const SHOT_SLOTS: usize = 5;

/// Her supplies besides energy, each a count and a capacity in whole units.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Supplies {
    /// Missiles, super missiles and power bombs.
    pub ammunition: EnumMap<Ammunition, Supply>,
    /// Reserve energy and its capacity.
    pub reserves: Supply,
}

/// The file the intro begins with, as file select makes it and options hand it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroFile {
    /// Her energy and its capacity, in whole energy.
    pub energy: Supply,
    /// Her supplies.
    pub supplies: Supplies,
    /// Her control map.
    pub controls: ControlBindings,
    /// The settings the player chose, moonwalk among them.
    pub settings: Settings,
}

/// Which control map an equipment change puts in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMapChoice {
    /// The intro's default control map: the change is the lend.
    Default,
    /// The player's own map: the change is the return.
    PlayersOwn,
}

/// The equipment change the intro sends as it begins (the lend) and as it ends (the return).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipmentChange {
    /// Her missile count and capacity, in whole missiles.
    pub missiles: Supply,
    /// The control map it puts in use.
    pub map: ControlMapChoice,
}

/// One of the domain's two inputs; each arrives at most once a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroInput {
    /// The file the intro begins with.
    File(IntroFile),
    /// The lend or the return.
    Change(EquipmentChange),
}

/// Whether she is on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Footing {
    /// On the ground.
    Ground,
    /// Off the ground.
    Air,
}

/// Whether she is dashing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DashMode {
    /// Not dashing.
    Off,
    /// Dashing.
    Dashing,
}

/// Whether her moves follow the pad.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PadFollowing {
    /// She follows the pad.
    Follows,
    /// She ignores the pad.
    Ignores,
}

/// Whether she is seated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seating {
    /// Not seated.
    Unseated,
    /// Seated.
    Seated,
}

/// The jump button as she was last drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum JumpButton {
    /// Up: not held.
    Up,
    /// Down: held.
    Down,
}

/// Whether a getaway shove is under way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GetawayShove {
    /// No shove.
    None,
    /// A shove is under way.
    Shoving,
}

/// Her horizontal speed: its size and the side it points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HorizontalSpeed {
    /// Its size, in pixels per frame.
    pub size: Fixed,
    /// The side it points to.
    pub side: Side,
}

/// A hit's push: the frames it has left and the side it pushes her to, kept once spent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Push {
    /// Frames left; none when no push is under way.
    pub left: PushFrames,
    /// The side it pushes her to.
    pub side: Side,
}

/// Her latest pose choice, and the one before it if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoseChoices {
    /// The latest choice.
    pub latest: Pose,
    /// The choice before it, if she has made one.
    pub before: Option<Pose>,
}

/// What her movement remembers from one frame to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovementMemory {
    /// Whether she follows the pad.
    pub pad: PadFollowing,
    /// Whether she is seated.
    pub seating: Seating,
    /// The frames she has held jump.
    pub jump_held_frames: u16,
    /// A hit's push.
    pub push: Push,
    /// A getaway shove.
    pub getaway: GetawayShove,
    /// Her pose choices.
    pub pose_choices: PoseChoices,
    /// Her latest travel each way.
    pub travels: DirectionalTravels,
    /// The jump button as she was last drawn.
    pub last_jump_button: JumpButton,
}

/// Her movement: centre, pose, speeds and what she remembers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Movement {
    /// Her centre.
    pub centre: Position,
    /// Her pose.
    pub pose: Pose,
    /// Her horizontal speed.
    pub horizontal_speed: HorizontalSpeed,
    /// Her dash speed.
    pub dash: Fixed,
    /// Her vertical speed, downward positive.
    pub vertical_speed: VerticalSpeed,
    /// Whether she is on the ground.
    pub footing: Footing,
    /// Ball bounces since she last rested.
    pub bounces: Bounces,
    /// Whether she is dashing.
    pub dash_mode: DashMode,
    /// What she remembers.
    pub memory: MovementMemory,
}

/// What the frame before left of her: her centre, two poses and her body's radii.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    /// Her centre on the frame before.
    pub previous_centre: Position,
    /// Her pose on the frame before.
    pub prior_pose: Pose,
    /// Her pose before that.
    pub older_pose: Pose,
    /// Her body's cached half-width and half-height, in whole pixels.
    pub radius: Radius,
}

/// Where her clip stands: its step and the frames its hold has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipProgress {
    /// The clip's step.
    pub step: u16,
    /// Frames left of the step's hold.
    pub hold_frames: u16,
}

/// Her appearance: her clip and the cannon's wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    /// Where her clip stands.
    pub clip: ClipProgress,
    /// Eligible control frames left before the cannon follows selection.
    pub cannon_wait: u16,
}

/// Energy still to be lost: whole energy and its fraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnergyLoss {
    /// Whole energy.
    pub whole: u16,
    /// Its fraction.
    pub fraction: u16,
}

/// Whether the low energy warning sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LowEnergyWarning {
    /// Silent.
    Silent,
    /// Sounding.
    Sounding,
}

/// Her health.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    /// Her energy and its capacity, in whole energy.
    pub energy: Supply,
    /// The fraction of her energy.
    pub energy_fraction: u16,
    /// Her energy as the previous frame left it, in whole energy.
    pub previous_energy: u16,
    /// Energy still to be lost.
    pub pending_loss: EnergyLoss,
    /// The low energy warning.
    pub warning: LowEnergyWarning,
    /// Frames left of her protection after a hit.
    pub protection_frames: u16,
    /// Frames left of her knockback.
    pub knockback_frames: u16,
}

/// Whether a shot slot holds a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotUse {
    /// No shot.
    Empty,
    /// A shot in flight.
    InFlight,
}

/// One shot slot: whether it holds a shot, and the fractions it retains on each axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotSlot {
    /// Whether it holds a shot.
    pub shot: SlotUse,
    /// Its retained fractions, x and y.
    pub retained: crate::Pair<u16>,
}

/// Her weapons: the selected item, her shot slots, the shots counted and the cooldown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weapons {
    /// Her selected item.
    pub selection: SelectedWeapon,
    /// Her shot slots.
    pub slots: [ShotSlot; SHOT_SLOTS],
    /// The shots counted.
    pub shots_counted: u16,
    /// Frames left before she can shoot again.
    pub cooldown_frames: u16,
}

/// Samus once the lend has created her.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroSamus {
    /// Her movement.
    pub movement: Movement,
    /// What the frame before left of her.
    pub history: History,
    /// Her appearance.
    pub appearance: Appearance,
    /// Her health.
    pub health: Health,
    /// Her weapons.
    pub weapons: Weapons,
    /// The control map in use when the first lend arrived, kept for the return.
    pub players_controls: ControlBindings,
}

/// Whether Samus exists yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presence {
    /// Not yet created: the file's energy and its capacity wait for her.
    Awaited(Supply),
    /// Created by the lend.
    Created(IntroSamus),
}

/// The domain's complete State.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroEntryState {
    /// Her supplies.
    pub supplies: Supplies,
    /// The control map in use; the weapons read its Shoot button.
    pub controls: ControlBindings,
    /// Her settings.
    pub settings: Settings,
    /// Whether Samus exists, and she herself once she does.
    pub samus: Presence,
}
