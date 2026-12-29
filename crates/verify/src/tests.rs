mod content;

use crate::decode::{DecodeError, directional_travel};
use crate::source::{self, SlotField, WramArray, WramBlock, WramByte, WramTable, WramWord};
use core::num::Wrapping;
use player::movement::{Direction, TravelDistance};

struct Word {
    offset: usize,
    value: u16,
}

impl Word {
    fn byte(&self, at: usize) -> Option<u8> {
        at.checked_sub(self.offset)
            .and_then(|index| self.value.to_le_bytes().get(index).copied())
    }
}

const TRAVEL_WORDS: [Word; 8] = [
    Word {
        offset: 0x0DAA,
        value: 0xFFFF,
    },
    Word {
        offset: 0x0DAC,
        value: 0x8000,
    },
    Word {
        offset: 0x0DAE,
        value: 2,
    },
    Word {
        offset: 0x0DB0,
        value: 0x2345,
    },
    Word {
        offset: 0x0DB2,
        value: 0xFFFE,
    },
    Word {
        offset: 0x0DB4,
        value: 0xFFFF,
    },
    Word {
        offset: 0x0DB6,
        value: 0,
    },
    Word {
        offset: 0x0DB8,
        value: 1,
    },
];

fn byte_at(words: &[Word], at: usize) -> u8 {
    words
        .iter()
        .rev()
        .find_map(|word| word.byte(at))
        .unwrap_or(0)
}

fn filled(length: usize, words: &[Word]) -> Vec<u8> {
    (0..length).map(|at| byte_at(words, at)).collect()
}

#[test]
fn movement_position_sources_read_independently_placed_words() {
    let wram = filled(
        0x10000,
        &[
            Word {
                offset: 0x0AF6,
                value: 0x1234,
            },
            Word {
                offset: 0x0AF8,
                value: 0x5678,
            },
            Word {
                offset: 0x0AFA,
                value: 0x9ABC,
            },
            Word {
                offset: 0x0AFC,
                value: 0xDEF0,
            },
        ],
    );
    for (source, expected) in [
        (source::SAMUS_X_POS, 0x1234),
        (source::SAMUS_X_SUBPOS, 0x5678),
        (source::SAMUS_Y_POS, 0x9ABC),
        (source::SAMUS_Y_SUBPOS, 0xDEF0),
    ] {
        assert_eq!(source.read(&wram), Ok(expected));
    }
}

#[test]
fn directional_observations_preserve_sign_fraction_and_direction() {
    let wram = filled(0x10000, &TRAVEL_WORDS);
    let actual = directional_travel(&wram).unwrap();
    for (direction, expected) in [
        (Direction::Left, 0xFFFF_8000),
        (Direction::Right, 0x0002_2345),
        (Direction::Up, 0xFFFE_FFFF),
        (Direction::Down, 1),
    ] {
        assert_eq!(actual[direction], TravelDistance(Wrapping(expected)));
    }
    assert_eq!(
        directional_travel(wram.get(..0x0DB9).expect("a short WRAM")),
        Err(DecodeError::WramTooShort {
            region: "SAMUS_DOWN_TRAVEL_FRACTION"
        })
    );
}

const SYNTHETIC_BYTE: WramByte = WramByte {
    name: "synthetic byte",
    offset: 2,
};

const SYNTHETIC_WORD: WramWord = WramWord {
    name: "synthetic word",
    offset: 1,
};

const SYNTHETIC_BLOCK: WramBlock = WramBlock {
    name: "synthetic block",
    offset: 1,
    len: 2,
};

#[test]
fn source_reads_preserve_endianness() {
    let complete: [u8; 3] = [0x31, 0x82, 0x49];
    let expected_block: [u8; 2] = [0x82, 0x49];
    assert_eq!(SYNTHETIC_BYTE.read(&complete), Ok(0x49));
    assert_eq!(SYNTHETIC_WORD.read(&complete), Ok(0x4982));
    assert_eq!(
        SYNTHETIC_BLOCK.read(&complete),
        Ok(expected_block.as_slice())
    );
    let outside = WramBlock {
        offset: u32::MAX,
        ..SYNTHETIC_BLOCK
    };
    assert_eq!(
        outside.read(&complete),
        Err(DecodeError::WramTooShort {
            region: "synthetic block"
        })
    );
}

#[test]
fn source_reads_reject_truncation() {
    let truncated: [u8; 2] = [0x31, 0x82];
    assert_eq!(
        SYNTHETIC_BYTE.read(&truncated),
        Err(DecodeError::WramTooShort {
            region: "synthetic byte"
        })
    );
    assert_eq!(
        SYNTHETIC_WORD.read(&truncated),
        Err(DecodeError::WramTooShort {
            region: "synthetic word"
        })
    );
    assert_eq!(
        SYNTHETIC_BLOCK.read(&truncated),
        Err(DecodeError::WramTooShort {
            region: "synthetic block"
        })
    );
}

const SYNTHETIC_TABLE: WramTable = WramTable {
    name: "synthetic table",
    offset: 6,
    stride: 4,
};

const SYNTHETIC_FIELD: SlotField = SlotField {
    name: "synthetic field",
    offset: 2,
};

const SYNTHETIC_ARRAY: WramArray = WramArray {
    name: "synthetic array",
    offset: 6,
};

#[test]
fn table_and_array_readers_reject_address_wraparound() {
    let table = SYNTHETIC_TABLE;
    let field = SYNTHETIC_FIELD;
    let array = SYNTHETIC_ARRAY;
    let bytes = filled(
        20,
        &[
            Word {
                offset: 16,
                value: 0x1234,
            },
            Word {
                offset: 10,
                value: 0xABCD,
            },
        ],
    );
    assert_eq!(table.word(field, 2).unwrap().read(&bytes), Ok(0x1234));
    assert_eq!(array.word(2).unwrap().read(&bytes), Ok(0xABCD));
    assert_eq!(
        table.word(field, u16::MAX),
        Err(DecodeError::WramTooShort {
            region: "synthetic field"
        })
    );
    assert_eq!(
        array.word(u16::MAX),
        Err(DecodeError::WramTooShort {
            region: "synthetic array"
        })
    );
}

#[test]
fn table_and_array_offsets_past_the_address_space_are_refused() {
    let table = SYNTHETIC_TABLE;
    let array = SYNTHETIC_ARRAY;
    assert_eq!(
        WramTable {
            offset: u16::MAX,
            ..table
        }
        .word(SYNTHETIC_FIELD, 0),
        Err(DecodeError::WramTooShort {
            region: "synthetic field"
        })
    );
    assert_eq!(
        WramArray {
            offset: u16::MAX,
            ..array
        }
        .word(1),
        Err(DecodeError::WramTooShort {
            region: "synthetic array"
        })
    );
}
