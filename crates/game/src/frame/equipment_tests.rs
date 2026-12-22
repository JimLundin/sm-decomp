use super::{Progress, equipment_at_start};
use crate::exact::save_files::{Format, gear_words};
use ::save_files::{EncodedRun, SaveFormat, UnnamedParts};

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
    let mut selected = Format::test_format().decode(&EncodedRun::zeroed());
    selected
        .profile
        .in_use
        .items
        .insert(types::Item::SpringBall);
    selected.profile.in_use.unnamed = UnnamedParts(1);
    selected.profile.owned.unnamed = UnnamedParts(2);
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
