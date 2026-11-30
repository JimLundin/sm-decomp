#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};
use types::WholeEnergy;
use types::bounded::Bounded;

const REFERENCE_THRESHOLD_COUNT: u16 = 30;
pub const REFERENCE_WARNING_THRESHOLD: WholeEnergy =
    WholeEnergy::new(REFERENCE_THRESHOLD_COUNT).unwrap();
const BORROWED_COUNT: u16 = 1;
const BORROW: WholeEnergy = WholeEnergy::new(BORROWED_COUNT).unwrap();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnergyAmount {
    pub whole: WholeEnergy,
    pub fraction: u16,
}

impl EnergyAmount {
    pub const ZERO: Self = Self {
        whole: WholeEnergy::ZERO,
        fraction: 0,
    };

    const fn less_whole(self, worth: WholeEnergy) -> Self {
        Self {
            whole: self.whole.saturating_sub(worth),
            fraction: self.fraction,
        }
    }

    const fn reduced_by(self, loss: EnergyLoss) -> Self {
        let borrow = if self.fraction < loss.fraction {
            BORROW
        } else {
            WholeEnergy::ZERO
        };
        let Some(left) = self.whole.checked_sub(loss.whole) else {
            return Self::ZERO;
        };
        let Some(whole) = left.checked_sub(borrow) else {
            return Self::ZERO;
        };
        Self {
            whole,
            fraction: self.fraction.wrapping_sub(loss.fraction),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnergyLoss {
    pub whole: WholeEnergy,
    pub fraction: u16,
}

impl EnergyLoss {
    pub const ZERO: Self = Self {
        whole: WholeEnergy::ZERO,
        fraction: 0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Warning {
    Off,
    On,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WarningSound {
    None,
    Start,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Impact {
    Absent,
    EligibleHit { worth: WholeEnergy },
}

const HIT_GRANT_FRAMES: u16 = 96;

types::bounded_quantity! {
    pub struct ProtectionFrames(Bounded<u8, 0, HIT_GRANT_FRAMES>) as u8;
}

impl ProtectionFrames {
    pub const ZERO: Self = Self(Bounded::LOWEST);
    pub const HIT_GRANT: Self = Self(Bounded::HIGHEST);

    const fn spent_one(self) -> Self {
        Self(self.0.saturating_predecessor())
    }

    const fn is_positive(self) -> bool {
        self.0.predecessor().is_some()
    }
}

impl Warning {
    const fn judged(self, whole: WholeEnergy, rules: Rules) -> (Self, WarningSound) {
        let low = whole.get() <= rules.warning_threshold.get();
        match (self, low) {
            (Self::Off, true) => (Self::On, WarningSound::Start),
            (Self::On, false) => (Self::Off, WarningSound::Stop),
            (Self::Off, false) | (Self::On, true) => (self, WarningSound::None),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub energy: EnergyAmount,
    pub pending_loss: EnergyLoss,
    pub warning: Warning,
    pub protection: ProtectionFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayedFrame {
    pub state: State,
    pub warning_sound: WarningSound,
    pub protection_drawn: ProtectionFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub warning_threshold: WholeEnergy,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        warning_threshold: REFERENCE_WARNING_THRESHOLD,
    };
}

impl State {
    #[must_use]
    pub const fn start_of_play(energy: WholeEnergy) -> Self {
        Self {
            energy: EnergyAmount {
                whole: energy,
                fraction: 0,
            },
            pending_loss: EnergyLoss::ZERO,
            warning: Warning::Off,
            protection: ProtectionFrames::ZERO,
        }
    }

    #[must_use]
    pub const fn play_frame(self, impact: Impact, rules: &Rules) -> PlayedFrame {
        let (energy, protection_drawn) = self.hit(impact);
        let energy = energy.reduced_by(self.pending_loss);
        let (warning, warning_sound) = self.warning.judged(energy.whole, *rules);
        PlayedFrame {
            state: Self {
                energy,
                pending_loss: EnergyLoss::ZERO,
                warning,
                protection: protection_drawn.spent_one(),
            },
            warning_sound,
            protection_drawn,
        }
    }

    #[must_use]
    pub const fn refilled(self, capacity: WholeEnergy) -> Self {
        Self {
            energy: EnergyAmount {
                whole: capacity,
                fraction: self.energy.fraction,
            },
            ..self
        }
    }

    /// Replaces the remaining protection with the encounter's grant after the actor turn.
    #[must_use]
    pub const fn apply_ring_protection(self, protection: ProtectionFrames) -> Self {
        Self { protection, ..self }
    }

    const fn hit(self, impact: Impact) -> (EnergyAmount, ProtectionFrames) {
        match impact {
            Impact::EligibleHit { worth } if !self.protection.is_positive() => {
                (self.energy.less_whole(worth), ProtectionFrames::HIT_GRANT)
            }
            Impact::EligibleHit { .. } | Impact::Absent => (self.energy, self.protection),
        }
    }
}
