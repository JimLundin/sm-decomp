use enum_map::EnumMap;
use serde::{Deserialize, Serialize};
use types::{file_select::Slot, fixed_length};
pub(crate) const PAYLOAD_WORDS: usize = 814;

pub(crate) const RETAINED_BYTES: usize = 3_260;

pub(crate) const SPARE_WORDS: usize = 4;

pub(crate) const MARK_BYTES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CompletionMark(pub [u8; MARK_BYTES]);

pub(crate) const IMAGE_BYTES: usize = 8_192;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct CheckPair {
    pub sum: u16,
    pub complement: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ImageSlot {
    pub payload: EncodedRun,
    pub primary: CheckPair,
    pub mirror: CheckPair,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RememberedSelection {
    pub slot_word: u16,
    pub check_word: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RetainedCartridgeData {
    pub bytes: RetainedBytes,
    pub spare_words: [u16; SPARE_WORDS],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ImageData {
    pub slots: EnumMap<Slot, ImageSlot>,
    pub selection: RememberedSelection,
    pub mark: CompletionMark,
    pub retained: RetainedCartridgeData,
}
