use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOffer};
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

    const fn reduced_by(self, loss: Self) -> Self {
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
pub enum Warning {
    Off,
    On,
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

struct WarningChange {
    warning: Warning,
    sound: Option<EffectOffer>,
}

impl Warning {
    const fn judged(self, whole: WholeEnergy, threshold: WholeEnergy) -> WarningChange {
        let warning = if whole.get() <= threshold.get() {
            Self::On
        } else {
            Self::Off
        };
        let sound = match (self, warning) {
            (Self::Off, Self::On) => Some(EffectOffer::usual(CueId::LowEnergyWarning)),
            (Self::On, Self::Off) => Some(EffectOffer::usual(CueId::ContactSilence)),
            (Self::Off, Self::Off) | (Self::On, Self::On) => None,
        };
        WarningChange { warning, sound }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub energy: EnergyAmount,
    pub pending_loss: EnergyAmount,
    pub warning: Warning,
    pub protection: ProtectionFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayedFrame {
    pub state: State,
    pub warning_sound: Option<EffectOffer>,
    pub protection_drawn: ProtectionFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthRules {
    pub warning_threshold: WholeEnergy,
}

impl HealthRules {
    pub const REFERENCE: Self = Self {
        warning_threshold: REFERENCE_WARNING_THRESHOLD,
    };
}

struct HitResult {
    energy: EnergyAmount,
    protection: ProtectionFrames,
}

impl State {
    pub const fn hold_energy(&mut self, energy: EnergyAmount) {
        self.energy = energy;
    }

    #[must_use]
    pub const fn start_of_play(energy: WholeEnergy) -> Self {
        Self {
            energy: EnergyAmount {
                whole: energy,
                fraction: 0,
            },
            pending_loss: EnergyAmount::ZERO,
            warning: Warning::Off,
            protection: ProtectionFrames::ZERO,
        }
    }

    #[must_use]
    pub const fn play_frame(self, impact: Impact, rules: &HealthRules) -> PlayedFrame {
        let HitResult {
            energy,
            protection: protection_drawn,
        } = self.hit(impact);
        let remaining = energy.reduced_by(self.pending_loss);
        let WarningChange { warning, sound } = self
            .warning
            .judged(remaining.whole, rules.warning_threshold);
        PlayedFrame {
            state: Self {
                energy: remaining,
                pending_loss: EnergyAmount::ZERO,
                warning,
                protection: protection_drawn.spent_one(),
            },
            warning_sound: sound,
            protection_drawn,
        }
    }

    #[must_use]
    pub const fn energy_after_hit(self, impact: Impact) -> WholeEnergy {
        self.hit(impact).energy.whole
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

    pub const fn ring_protect(&mut self, protection: ProtectionFrames) {
        self.protection = protection;
    }

    pub const fn count_down_protection(&mut self, rules: &HealthRules) {
        self.protection = self.play_frame(Impact::Absent, rules).state.protection;
    }

    #[must_use]
    pub const fn apply_ring_protection(self, protection: ProtectionFrames) -> Self {
        Self { protection, ..self }
    }

    const fn hit(self, impact: Impact) -> HitResult {
        match impact {
            Impact::EligibleHit { worth } => self.take_hit(worth),
            Impact::Absent => self.unhurt(),
        }
    }

    const fn take_hit(self, worth: WholeEnergy) -> HitResult {
        if self.protection.is_positive() {
            self.unhurt()
        } else {
            HitResult {
                energy: self.energy.less_whole(worth),
                protection: ProtectionFrames::HIT_GRANT,
            }
        }
    }

    const fn unhurt(self) -> HitResult {
        HitResult {
            energy: self.energy,
            protection: self.protection,
        }
    }
}
