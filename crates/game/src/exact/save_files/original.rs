use super::{
    BatteryImage, CartridgeImage, Check, CompletionMark, Format, RememberedSelection,
    RetainedCartridgeData, Rules, SlotRecord, image, integrity_pair, selection_of,
};
use enum_map::EnumMap;
use save_files::{Cartridge, CheckValue, Completion, RetainedCheck, SaveFilesState, StoredRun};
use types::file_select::Slot;

pub(crate) struct Admission {
    pub state: SaveFilesState,
    pub original: Original,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Original {
    checks: EnumMap<Slot, [Option<Check>; 2]>,
    selected: Option<RememberedSelection>,
    mark: Option<CompletionMark>,
    retained: RetainedCartridgeData,
}

const fn retained(check: Check) -> RetainedCheck {
    if check.sum == !check.complement {
        RetainedCheck::Complete(CheckValue(check.sum))
    } else {
        RetainedCheck::Malformed
    }
}

const fn malformed(check: Check) -> Option<Check> {
    match retained(check) {
        RetainedCheck::Malformed => Some(check),
        RetainedCheck::Complete(_) => None,
    }
}

const fn pair(value: RetainedCheck, old: Option<Check>) -> Option<Check> {
    match value {
        RetainedCheck::Complete(CheckValue(sum)) => Some(Check {
            sum,
            complement: u16::MAX.strict_sub(sum),
        }),
        RetainedCheck::Malformed => old,
    }
}

impl Format {
    #[must_use]
    pub const fn rules(&self) -> Rules<'_> {
        Rules {
            cells: &self.0.projection,
        }
    }

    fn status(&self, mark: CompletionMark) -> Completion {
        if mark == self.0.completed {
            Completion::Completed
        } else if mark == self.0.incomplete {
            Completion::Incomplete
        } else {
            Completion::Other
        }
    }

    pub(crate) fn admit(&self, image: &BatteryImage) -> Admission {
        let physical = self.cartridge(image);
        let slots = EnumMap::from_fn(|slot| {
            let file = &physical.slots[slot];
            save_files::SlotRecord {
                payload: StoredRun {
                    run: self.decode(&file.payload),
                    check: CheckValue(integrity_pair(&file.payload).sum),
                },
                primary: retained(file.primary),
                mirror: retained(file.mirror),
            }
        });
        let mark = self.status(physical.mark);
        let selection = image::selected(physical.selection);
        let original = Original {
            checks: physical
                .slots
                .map(|_, file| [malformed(file.primary), malformed(file.mirror)]),
            selected: Some(physical.selection)
                .filter(|&old| selection.map(selection_of) != Some(old)),
            mark: match mark {
                Completion::Other => Some(physical.mark),
                Completion::Completed | Completion::Incomplete => None,
            },
            retained: physical.retained,
        };
        let state = self.rules().mount(Cartridge {
            slots,
            selection,
            mark,
        });
        Admission { state, original }
    }
}

impl Original {
    pub(crate) const fn selected(original: &mut Option<Self>) {
        if let Some(exact) = original {
            let _ = exact.selected.take();
        }
    }

    pub(crate) fn image(&self, format: &Format, value: &Cartridge) -> Option<BatteryImage> {
        let selected = self
            .selected
            .or_else(|| value.selection.map(selection_of))?;
        let Format(layout) = format;
        let mark = match value.mark {
            Completion::Completed => layout.completed,
            Completion::Incomplete => layout.incomplete,
            Completion::Other => self.mark?,
        };
        let encoded = |slot| {
            let record = &value.slots[slot];
            let [primary, mirror] = self.checks[slot];
            Some(SlotRecord {
                primary: pair(record.primary, primary)?,
                mirror: pair(record.mirror, mirror)?,
                payload: format.encode(&record.payload.run).ok()?,
            })
        };
        let slots = EnumMap::from_array([
            encoded(Slot::First)?,
            encoded(Slot::Second)?,
            encoded(Slot::Third)?,
        ]);
        Some(format.image(&CartridgeImage {
            slots,
            selection: selected,
            mark,
            retained: self.retained.clone(),
        }))
    }
}
