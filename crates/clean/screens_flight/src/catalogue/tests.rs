use super::catalogue;

#[test]
fn each_entry_has_its_own_row() {
    for (id, row) in catalogue() {
        assert_eq!(row.id, id);
    }
}
