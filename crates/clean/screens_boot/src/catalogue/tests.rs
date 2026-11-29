use super::*;

/// Each spec entry has exactly one row: every key holds the row that names it.
#[test]
fn every_entry_has_its_own_row() {
    for (id, behaviour) in catalogue() {
        assert_eq!(behaviour.id, id);
    }
}
