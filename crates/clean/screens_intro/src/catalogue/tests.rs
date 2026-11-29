use super::{ROWS, catalogue};

/// The rows name each entry once: the catalogue holds each row under its own id.
#[test]
fn each_entry_has_one_row() {
    for (id, row) in catalogue() {
        assert_eq!(row.id, id);
        assert_eq!(ROWS.iter().filter(|other| other.id == id).count(), 1);
    }
}
