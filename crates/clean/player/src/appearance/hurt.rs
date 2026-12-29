use render::RowColours;
use sound::{CueId, EffectOccasion, EffectOffer};
use types::WholeEnergy;

use crate::appearance::colours::{HurtCount, PulseObservations, Reading, Unrecognized};
use crate::appearance::inputs::{Activity, GrappleActivity, Inputs, MoveEvent, PulseColours};
use crate::appearance::sounds::spin_cue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PulseTint {
    Hurt,
    Suit,
}

const PULSE: [PulseTint; 6] = [
    PulseTint::Hurt,
    PulseTint::Suit,
    PulseTint::Hurt,
    PulseTint::Suit,
    PulseTint::Hurt,
    PulseTint::Suit,
];

const HURT_SOUND_COUNT: u8 = 2;

const SPIN_AGAIN_COUNT: u8 = 40;

pub(crate) struct Pulse {
    pub(crate) count: HurtCount,
    pub(crate) row: Option<RowColours>,
    pub(crate) sound: Option<EffectOffer>,
}

impl Pulse {
    pub(crate) const fn held(count: HurtCount) -> Self {
        Self {
            count,
            row: None,
            sound: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pulsed;

pub type PulseOutcome = Result<Pulsed, Unrecognized>;

#[must_use]
pub(crate) fn pushed(count: HurtCount, inputs: &Inputs) -> HurtCount {
    if inputs.moves.contains(MoveEvent::PushStarted) {
        HurtCount::STRUCK
    } else {
        count
    }
}

pub(crate) fn pulse(
    count: HurtCount,
    observed: PulseObservations,
    inputs: &Inputs,
    colours: &PulseColours,
) -> Result<Pulse, Unrecognized> {
    if count.is_pulsing() {
        pulsing(count, observed, inputs, colours)
    } else {
        Ok(Pulse::held(count))
    }
}

fn pulsing(
    count: HurtCount,
    observed: PulseObservations,
    inputs: &Inputs,
    colours: &PulseColours,
) -> Result<Pulse, Unrecognized> {
    let row = match tint(count) {
        None => None,
        Some(PulseTint::Hurt) => Some(colours.hurt),
        Some(PulseTint::Suit) => {
            if inputs.activities.contains(Activity::Cinematic) {
                Some(colours.cinematic_grey)
            } else {
                Some(colours.suits[observed.suit.read()?])
            }
        }
    };
    let next = count.next();
    let sound = if count.frames() == HURT_SOUND_COUNT {
        if inputs.activities.contains(Activity::Cinematic) {
            None
        } else {
            Some(EffectOffer::usual(CueId::Hurt))
        }
    } else {
        spin_again(next, observed.grapple, inputs)?
    };
    Ok(Pulse {
        count: next,
        row,
        sound,
    })
}

pub(crate) struct AppearanceDraw {
    pub(crate) hurt_count: HurtCount,
    pub(crate) energy: WholeEnergy,
}

#[must_use]
pub(crate) fn drawn(count: HurtCount, kept: WholeEnergy, energy: WholeEnergy) -> AppearanceDraw {
    let next_count = if energy < kept && !count.is_pulsing() {
        HurtCount::STRUCK
    } else {
        count
    };
    AppearanceDraw {
        hurt_count: next_count,
        energy,
    }
}

fn tint(count: HurtCount) -> Option<PulseTint> {
    let place = usize::from(count.frames().checked_sub(1)?);
    PULSE.get(place).copied()
}

fn spin_again(
    reached: HurtCount,
    grapple: Reading<GrappleActivity>,
    inputs: &Inputs,
) -> Result<Option<EffectOffer>, Unrecognized> {
    if reached.frames() == SPIN_AGAIN_COUNT {
        Ok(
            if grapple.read()? == GrappleActivity::Dormant
                && inputs.figure_after.pose.action.is_spin()
            {
                Some(EffectOffer::new(
                    spin_cue(inputs.items.spin()),
                    EffectOccasion::HurtSpinRestart,
                ))
            } else {
                None
            },
        )
    } else {
        Ok(None)
    }
}
