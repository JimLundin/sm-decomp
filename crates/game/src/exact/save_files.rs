mod run;
pub(crate) use run::visited_stations;

use ::save_files::{
    BatteryImage, Cartridge, CheckPair, CompletionMark, EncodedRun, MARK_BYTES,
    RememberedSelection, RetainedBytes, RetainedCartridgeData, RunSnapshot, SlotRecord,
};
use data::save_files::Layout;
use enum_map::EnumMap;
use save_files::SaveFormat;
use types::file_select::Slot::{First, Second, Third};

use crate::state::sram::{Check, Checks, SAVE_FILE_WORDS, SaveFile, SaveRam, UNUSED_WORDS, Unused};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Format(pub Layout);

const fn pair(check: Check) -> CheckPair {
    CheckPair {
        sum: check.sum,
        complement: check.complement,
    }
}

const fn check(pair: CheckPair) -> Check {
    Check {
        sum: pair.sum,
        complement: pair.complement,
    }
}

fn slot_record(SaveFile(bytes): &SaveFile, primary: Check, mirror: Check) -> SlotRecord {
    let mut payload = EncodedRun::zeroed();
    payload.as_mut_slice().copy_from_slice(bytes);
    SlotRecord {
        payload,
        primary: pair(primary),
        mirror: pair(mirror),
    }
}

fn save_file(slot: &SlotRecord) -> SaveFile {
    let mut words = [0; SAVE_FILE_WORDS];
    words.copy_from_slice(slot.payload.as_slice());
    SaveFile(words)
}

fn unused_words(cartridge: &Cartridge) -> Unused {
    let (retained_pairs, _) = cartridge.retained.bytes.as_slice().as_chunks::<2>();
    let CompletionMark(mark) = &cartridge.mark;
    let (mark_pairs, _) = mark.as_chunks::<2>();
    let words = retained_pairs
        .iter()
        .chain(mark_pairs)
        .map(|&bytes| u16::from_le_bytes(bytes))
        .chain([
            cartridge.selection.slot_word,
            cartridge.selection.check_word,
        ]);
    let mut unused = [0; UNUSED_WORDS];
    unused.copy_from_slice(&words.collect::<Vec<u16>>());
    Unused(unused)
}

impl SaveFormat for Format {
    fn completed_mark(&self) -> CompletionMark {
        self.0.completed
    }

    fn incomplete_mark(&self) -> CompletionMark {
        self.0.incomplete
    }

    fn encode(&self, run: &RunSnapshot) -> EncodedRun {
        self.encode_run(run)
    }

    fn decode(&self, payload: &EncodedRun) -> RunSnapshot {
        self.decode_run(payload)
    }

    fn cartridge(&self, image: &BatteryImage) -> Cartridge {
        let mut bytes = [0; ::save_files::IMAGE_BYTES];
        bytes.copy_from_slice(image.as_slice());
        let ram = SaveRam::from_bytes(&bytes);
        let [a, b, c] = ram.files;
        let [pa, pb, pc] = ram.checks.files;
        let [ma, mb, mc] = ram.mirror.files;
        let slots = EnumMap::from_fn(|slot| match slot {
            First => slot_record(&a, pa, ma),
            Second => slot_record(&b, pb, mb),
            Third => slot_record(&c, pc, mc),
        });
        let Unused([retained_and_mark @ .., slot_word, check_word]) = ram.unused;
        let unused_bytes = retained_and_mark.map(u16::to_le_bytes);
        let (retained_bytes, mark_bytes) = unused_bytes
            .as_flattened()
            .split_at_checked(::save_files::RETAINED_BYTES)
            .unwrap_or_default();
        let mut retained = RetainedBytes::zeroed();
        retained.as_mut_slice().copy_from_slice(retained_bytes);
        let mut mark = [0; MARK_BYTES];
        mark.copy_from_slice(mark_bytes);
        Cartridge {
            slots,
            selection: RememberedSelection {
                slot_word,
                check_word,
            },
            mark: CompletionMark(mark),
            retained: RetainedCartridgeData {
                bytes: retained,
                spare_words: [
                    ram.checks.spare.sum,
                    ram.checks.spare.complement,
                    ram.mirror.spare.sum,
                    ram.mirror.spare.complement,
                ],
            },
        }
    }

    fn image(&self, cartridge: &Cartridge) -> BatteryImage {
        let slots = [First, Second, Third].map(|slot| &cartridge.slots[slot]);
        let files = slots.map(save_file);
        let primary = slots.map(|slot| check(slot.primary));
        let mirror = slots.map(|slot| check(slot.mirror));
        let unused = unused_words(cartridge);
        let [sum, complement, mirror_sum, mirror_complement] = cartridge.retained.spare_words;
        let ram = SaveRam {
            checks: Checks {
                files: primary,
                spare: Check { sum, complement },
            },
            files,
            unused,
            mirror: Checks {
                files: mirror,
                spare: Check {
                    sum: mirror_sum,
                    complement: mirror_complement,
                },
            },
        };
        let mut image = BatteryImage::zeroed();
        image.as_mut_slice().copy_from_slice(&ram.to_bytes());
        image
    }
}

pub use run::{
    Unencodable, control_words, gear_words, profile_bytes, profile_from_bytes, progress_from_bytes,
    writable,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootProgress {
    Clearing(u16),
    Testing(u16),
    Restoring(u16),
    ClearingFiles(u16),
}

const IMAGE_WORDS: u16 = {
    let count = 4096;
    assert!(::save_files::IMAGE_BYTES == types::bounded::word_index(count) * size_of::<u16>());
    count
};

impl BootProgress {
    #[must_use]
    pub fn image(self, mut initial: BatteryImage) -> BatteryImage {
        let (words, _) = initial.as_mut_slice().as_chunks_mut::<2>();
        match self {
            Self::Clearing(first) => words
                .get_mut(usize::from(first)..)
                .unwrap_or_default()
                .fill([0; 2]),
            Self::Testing(first) => test_words(words, usize::from(first)),
            Self::Restoring(first) => restore_words(words, usize::from(first)),
            Self::ClearingFiles(count) => {
                let max = ::save_files::PAYLOAD_WORDS * 3;
                let rest = words.get_mut(8..).unwrap_or_default();
                let len = usize::from(count).min(max).min(rest.len());
                rest.get_mut(..len).unwrap_or_default().fill([0; 2]);
            }
        }
        initial
    }
}

fn test_words(words: &mut [[u8; 2]], first: usize) {
    if let Some((cleared, testing)) = words.split_at_mut_checked(first) {
        cleared.fill([0; 2]);
        pattern(testing, first);
    }
}

fn restore_words(words: &mut [[u8; 2]], first: usize) {
    if let Some((testing, _)) = words.split_at_mut_checked(first) {
        pattern(testing, 0);
    }
}

fn pattern(words: &mut [[u8; 2]], skip: usize) {
    let values: Vec<[u8; 2]> = (0..IMAGE_WORDS)
        .rev()
        .skip(skip)
        .take(words.len())
        .map(u16::to_le_bytes)
        .collect();
    words
        .get_mut(..values.len())
        .unwrap_or_default()
        .copy_from_slice(&values);
}

pub(crate) fn explored_cells(marked: &hud::MapCellSet) -> data::map::MapCells {
    use data::map::{MAP_ROWS, MapCells};
    let rows: Vec<u64> = (0..i32::from(MAP_ROWS))
        .map(|y| explored_row(marked, y))
        .collect();
    MapCells(rows.try_into().unwrap_or_default())
}

fn explored_row(marked: &hud::MapCellSet, y: i32) -> u64 {
    (0..i32::from(data::map::MAP_COLUMNS))
        .rev()
        .map(|x| u64::from(marked.has_place(types::Pair { x, y })))
        .fold(0, |row, explored| (row << 1) | explored)
}

#[cfg(test)]
impl Format {
    pub(crate) fn test_format() -> Self {
        Self(Layout {
            completed: CompletionMark([1; MARK_BYTES]),
            incomplete: CompletionMark([2; MARK_BYTES]),
            projection: [
                Vec::from([47, 12, 47]),
                Vec::from([33]),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::from([0; 323]),
            ],
        })
    }
}

#[cfg(test)]
mod tests;
