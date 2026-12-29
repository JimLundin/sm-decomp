use super::{Progress, equipment_at_start};
use crate::exact::save_files::{Format, gear_words};
use ::save_files::{EncodedRun, Gear, PlayerProfile, RunSnapshot, SaveFormat, UnnamedParts};

#[test]
fn blackout_entry_takes_live_items_and_only_the_selected_unnamed_bits() {
    let mut progress = Progress::default();
    progress
        .inventory
        .items_switched_on
        .insert(types::Item::VariaSuit);
    progress
        .inventory
        .beams_switched_on
        .insert(types::Beam::Ice);
    let selected = selected_run();
    let snapshot = equipment_at_start(&progress, Some(&selected));
    progress
        .inventory
        .items_switched_on
        .remove(types::Item::VariaSuit);
    let current = equipment_at_start(&progress, Some(&selected));
    let scoped = equipment_at_start(&progress, None);
    assert_eq!(gear_words(&snapshot), [0x11, 2]);
    assert_eq!(gear_words(&current), [0x10, 2]);
    assert_eq!(gear_words(&scoped), [0, 2]);
}

fn selected_run() -> RunSnapshot {
    let zeroed = Format::test_format().decode(&EncodedRun::zeroed());
    let profile = zeroed.profile.clone();
    let in_use = profile.in_use;
    let owned = profile.owned;
    RunSnapshot {
        profile: PlayerProfile {
            in_use: Gear {
                items: in_use
                    .items
                    .members()
                    .into_iter()
                    .chain([types::Item::SpringBall])
                    .collect(),
                unnamed: UnnamedParts(1),
                ..in_use
            },
            owned: Gear {
                unnamed: UnnamedParts(2),
                ..owned
            },
            ..profile
        },
        ..zeroed
    }
}
