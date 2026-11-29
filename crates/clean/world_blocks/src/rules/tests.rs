use core::fmt::Debug;

use super::*;

/// Each member of `K` is named by exactly one of `rows`; a failure names the member.
fn names_every_member_once<K: Enum + Debug + PartialEq, A: Clone>(table: &str, rows: &[Row<K, A>]) {
    for (member, ()) in EnumMap::<K, ()>::from_fn(|_| ()) {
        let count = rows.iter().filter(|row| row.member == member).count();
        assert_eq!(count, 1, "{table}: {member:?} is named by {count} rows");
    }
}

#[test]
fn each_rule_table_names_every_member_of_its_enum_once() {
    names_every_member_once("the families' rows", &FAMILY_ROWS);
    names_every_member_once("the rows of the cells marked Nothing", &MARKED_NOTHING_ROWS);
}
