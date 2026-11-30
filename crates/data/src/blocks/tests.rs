use super::*;

#[test]
fn a_cell_past_its_tables_is_refused_by_its_kind() {
    assert!(past_table(0x3, 0x50));
    assert!(!past_table(0x3, 0x46));
    assert!(past_table(0xb, 0x1a));
    assert!(!past_table(0x3, 0x1a));
    assert!(past_table(0xc, 0x88));
    assert!(!past_table(0x4, 0x88));
    assert!(past_table(0xf, 0x10));
    assert!(!past_table(0x8, 0x50));
}
