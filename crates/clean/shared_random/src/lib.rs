#![cfg(not(doctest))]

use serde::{Deserialize, Serialize};
use types::bounded::add_words;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RandomNumber(pub u16);

impl RandomNumber {
    #[must_use]
    pub const fn value(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RandomSequence {
    pub number: RandomNumber,
}

const POWER_ON_NUMBER: RandomNumber = RandomNumber(97);
const DIGIT_BASE: u16 = 256;
const MULTIPLIER: u16 = 5;
const HIGH_DIGIT_BIAS: u16 = DIGIT_BASE;
const FINAL_BIAS: u16 = 17;

#[must_use]
pub const fn power_on_random_reset() -> RandomSequence {
    RandomSequence {
        number: POWER_ON_NUMBER,
    }
}

impl RandomNumber {
    #[must_use]
    pub const fn word(self) -> u16 {
        self.0
    }

    #[must_use]
    pub fn next_draw(self) -> Self {
        let [low, high] = self.0.to_le_bytes();
        let low_product = u16::from(low).strict_mul(MULTIPLIER);
        let high_product = u16::from(high).strict_mul(MULTIPLIER) % DIGIT_BASE;
        let biased = add_words(
            high_product.strict_mul(DIGIT_BASE),
            low_product.strict_add(HIGH_DIGIT_BIAS),
        );
        let final_bias = FINAL_BIAS.strict_add(biased.carry.bit());
        Self(add_words(biased.value.get(), final_bias).value.get())
    }
}

impl RandomSequence {
    fn advance(&mut self) -> RandomNumber {
        let drawn = self.number.next_draw();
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
