#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RandomNumber(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomSequence {
    pub number: RandomNumber,
}

const POWER_ON_NUMBER: RandomNumber = RandomNumber(97);
const DIGIT_BASE: u32 = 256;
const MULTIPLIER: u32 = 5;
const HIGH_DIGIT_BIAS: u32 = 1;
const FINAL_BIAS: u32 = 17;
const SEQUENCE_MODULUS: u32 = 65_536;

#[must_use]
pub const fn power_on_random_reset() -> RandomSequence {
    RandomSequence {
        number: POWER_ON_NUMBER,
    }
}

impl RandomNumber {
    fn next(self) -> Self {
        let [low, high] = self.0.to_le_bytes();
        let low_product = u32::from(low).wrapping_mul(MULTIPLIER);
        let high_product = u32::from(high).wrapping_mul(MULTIPLIER) % DIGIT_BASE;
        let biased = low_product.wrapping_add(
            high_product
                .wrapping_add(HIGH_DIGIT_BIAS)
                .wrapping_mul(DIGIT_BASE),
        );
        let carry = biased / SEQUENCE_MODULUS;
        let drawn = biased.wrapping_add(FINAL_BIAS).wrapping_add(carry);
        let [drawn_low, drawn_high, ..] = drawn.to_le_bytes();
        Self(u16::from_le_bytes([drawn_low, drawn_high]))
    }
}

impl RandomSequence {
    fn advance(&mut self) -> RandomNumber {
        let drawn = self.number.next();
        self.number = drawn;
        drawn
    }
}

pub fn advance_random(sequence: &mut RandomSequence) -> RandomNumber {
    sequence.advance()
}

pub fn advance_random_by(sequence: &mut RandomSequence, draws: u16) {
    for _ in 0..draws {
        let _ = advance_random(sequence);
    }
}

pub fn work_start_draw(sequence: &mut RandomSequence) -> RandomNumber {
    advance_random(sequence)
}
