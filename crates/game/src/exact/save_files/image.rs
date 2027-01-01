use crate::state::sram::Check;
use data::save_files::CompletionMark;
use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::{bounded::add_words, file_select::Slot, fixed_length};

pub const PAYLOAD_WORDS: usize = crate::state::sram::SAVE_FILE_WORDS;

const RETAINED_BYTES: usize = 3_260;

const SPARE_WORDS: usize = 4;

pub const IMAGE_BYTES: usize = crate::state::sram::SAVE_RAM_BYTES;

fixed_length!(
    EncodedRun,
    u16,
    "Vec<u16>",
    PAYLOAD_WORDS,
    "A file's run as the format encodes it: all 814 unsigned 16-bit words, which the checks \
     sum. Zeroed, it is a cleared file."
);

fixed_length!(
    RetainedBytes,
    u8,
    "Vec<u8>",
    RETAINED_BYTES,
    "The cartridge's 3,260 opaque bytes, which no request changes."
);

fixed_length!(
    BatteryImage,
    u8,
    "Vec<u8>",
    IMAGE_BYTES,
    "The whole 8,192-byte battery image, as the format lays the cartridge out."
);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotRecord {
    pub payload: EncodedRun,
    pub primary: Check,
    pub mirror: Check,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedSelection {
    pub slot_word: u16,
    pub check_word: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetainedCartridgeData {
    pub bytes: RetainedBytes,
    pub spare_words: [u16; SPARE_WORDS],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CartridgeImage {
    pub slots: EnumMap<Slot, SlotRecord>,
    pub selection: RememberedSelection,
    pub mark: CompletionMark,
    pub retained: RetainedCartridgeData,
}

#[must_use]
pub fn integrity_pair(payload: &EncodedRun) -> Check {
    let sum = payload
        .as_slice()
        .iter()
        .fold(0_u16, |sum, &word| add_words(sum, word).value.get());
    Check {
        sum,
        complement: u16::MAX.strict_sub(sum),
    }
}

#[must_use]
const fn slot_number(slot: Slot) -> u16 {
    match slot {
        Slot::First => 0,
        Slot::Second => 1,
        Slot::Third => 2,
    }
}

const fn numbered_slot(number: u16) -> Option<Slot> {
    match number {
        0 => Some(Slot::First),
        1 => Some(Slot::Second),
        2 => Some(Slot::Third),
        _ => None,
    }
}

#[must_use]
pub const fn selection_of(slot: Slot) -> RememberedSelection {
    let number = slot_number(slot);
    RememberedSelection {
        slot_word: number,
        check_word: u16::MAX.strict_sub(number),
    }
}

#[must_use]
pub(crate) const fn selected(selection: RememberedSelection) -> Option<Slot> {
    if selection.slot_word & selection.check_word == 0 {
        numbered_slot(selection.slot_word)
    } else {
        None
    }
}
