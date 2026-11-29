//! Spec: `HurtColours`. Her hurt colours: a fall in her energy or a push's start pulses her
//! colours, three frames in her hurt colours each followed by a frame in her suit's, then her
//! suit's colours hold while the hurt count runs out. The push's two poses, `Recoiling` and
//! `Leaping`, are ordinary figures with clips of their own, which start and play as every clip
//! does.
//!
//! The rule runs in three parts of the frame, each changing only what is its own: her movement
//! starts the count at a push ([`pushed`]); the palette opportunity pulses her colours by the
//! count and moves it on ([`pulse`]); her normal drawing, the frame's last, judges a fall
//! against the energy her drawing keeps and then keeps her energy ([`drawn`]). A frame without
//! one of these parts leaves what that part would change as it was.

use types::{RowColours, WholeEnergy};

use crate::colours::{HurtCount, PulseObservations, Reading, Unrecognized};
use crate::inputs::{Activity, GrappleActivity, Inputs, MoveEvent, PulseColours};
use crate::sounds::{Sound, Spin};

/// The colours a count of the pulse shows in her row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PulseTint {
    /// Her hurt colours.
    Hurt,
    /// Her suit's colours, or the cinematic's grey while a cinematic is active.
    Suit,
}

/// Spec: `HurtColours`. The pulse, the one place that decides which colours she shows on each
/// count: on counts 1 to 6 in turn, her hurt colours then her suit's, three times. From count 7
/// on, her row is left as it is.
const PULSE: [PulseTint; 6] = [
    PulseTint::Hurt,
    PulseTint::Suit,
    PulseTint::Hurt,
    PulseTint::Suit,
    PulseTint::Hurt,
    PulseTint::Suit,
];

/// Spec: `HurtColours`. The count on which the pulse asks for the hurt sound: 2, its second
/// frame.
const HURT_SOUND_COUNT: u8 = 2;

/// Spec: `HurtColours`. The count whose reaching asks for her spin's sound again: 40.
const SPIN_AGAIN_COUNT: u8 = 40;

/// What the pulse leaves: the hurt count, the colours her row of the current colours takes
/// (none: left as it is), and the sound asked for, at most one.
pub type Pulse = (HurtCount, Option<RowColours>, Option<Sound>);

/// Spec: `HurtColours`. The pulse decided its palette opportunity: the count, her row and the
/// sound asked for are as it leaves them, the count 0's nothing changed included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pulsed;

/// What the pulse at a frame's palette opportunity ends in: pulsed, or unrecognized, where a
/// fact the count reads is unreadable and the count and her row are as they were.
pub type PulseOutcome = Result<Pulsed, Unrecognized>;

/// Spec: `HurtColours`, her movement's part. A push started this frame sets the count to 1,
/// whatever it was; otherwise it stays as it is.
#[must_use]
pub fn pushed(count: HurtCount, inputs: &Inputs) -> HurtCount {
    if inputs.moves[MoveEvent::PushStarted] {
        HurtCount::STRUCK
    } else {
        count
    }
}

/// Spec: `HurtColours`, the palette opportunity's part, with `observed` the pulse's own
/// observation of it and `colours` the content's. The pulse reads only its own facts: whether a
/// cinematic is active and her figure as the frame ends, from `inputs`, and the suit selection
/// and the grapple's activity, from `observed`.
///
/// With the count above 0, her row takes the colours the pulse gives that count, the count 2 asks
/// for `Hurt` unless a cinematic is active, and the count goes up by 1. Reaching 40 while she
/// spins or wall jumps with the grapple dormant asks for her spin's sound again; reaching 60 it
/// is 0. The count 0 changes nothing. The target colours are left as they are.
///
/// # Errors
///
/// `Unrecognized` where the count reads a fact that is unreadable: the suit selection on a count
/// of 2, 4 or 6 with no cinematic active, or the grapple's activity as the count reaches 40.
pub fn pulse(
    count: HurtCount,
    observed: PulseObservations,
    inputs: &Inputs,
    colours: &PulseColours,
) -> Result<Pulse, Unrecognized> {
    if !count.pulsing() {
        return Ok((count, None, None));
    }
    let cinematic = inputs.activities[Activity::Cinematic];
    let row = match tint(count) {
        None => None,
        Some(PulseTint::Hurt) => Some(colours.hurt),
        Some(PulseTint::Suit) if cinematic => Some(colours.cinematic_grey),
        Some(PulseTint::Suit) => Some(colours.suits[observed.suit.read()?]),
    };
    let next = count.next();
    let sound = if count.frames() == HURT_SOUND_COUNT {
        (!cinematic).then_some(Sound::Hurt)
    } else {
        spin_again(next, observed.grapple, inputs)?
    };
    Ok((next, row, sound))
}

/// Spec: `HurtColours`, her normal drawing's part, at the frame's end after Health. Her energy
/// fell when `energy`, hers as the frame leaves Health, is below `kept`, the energy her drawing
/// keeps as the drawing finds it: then, with no pulse under way, the count is 1, so her colours
/// change from the next frame's palette opportunity; a fall mid-pulse changes nothing. Then the
/// drawing keeps `energy`, a fall or not. Gives the count and the energy her drawing keeps.
#[must_use]
pub fn drawn(count: HurtCount, kept: WholeEnergy, energy: WholeEnergy) -> (HurtCount, WholeEnergy) {
    let count = if energy < kept && !count.pulsing() {
        HurtCount::STRUCK
    } else {
        count
    };
    (count, energy)
}

/// The colours the pulse gives `count`, if it is one of its counts.
fn tint(count: HurtCount) -> Option<PulseTint> {
    let place = usize::from(count.frames().checked_sub(1)?);
    PULSE.get(place).copied()
}

/// Spec: `HurtColours`. Her spin's sound again, as her items choose it (`Spin::of`), where the
/// count `reached` is 40, the grapple is dormant and her figure as the frame ends spins or wall
/// jumps. The grapple is read only as the count reaches 40, and unreadable then leaves the frame
/// unrecognized.
fn spin_again(
    reached: HurtCount,
    grapple: Reading<GrappleActivity>,
    inputs: &Inputs,
) -> Result<Option<Sound>, Unrecognized> {
    if reached.frames() != SPIN_AGAIN_COUNT {
        return Ok(None);
    }
    let again =
        grapple.read()? == GrappleActivity::Dormant && inputs.figure_after.pose.action.spins();
    Ok(again.then(|| Spin::of(&inputs.items).sound()))
}
