use enum_map::{Enum, EnumMap};

/// Whether `rows`, a table keyed by the enum `K`, names each member of `K` exactly once.
pub fn names_each_member_once<K: Enum, R>(rows: &[R], member: fn(&R) -> K) -> bool {
    let mut named: EnumMap<K, u8> = EnumMap::default();
    for row in rows {
        named[member(row)] = named[member(row)].saturating_add(1);
    }
    named.values().all(|&times| times == 1)
}

#[test]
fn a_table_missing_a_member_is_refused() {
    #[derive(Clone, Copy, Enum)]
    enum Two {
        A,
        B,
    }
    assert!(names_each_member_once::<Two, Two>(
        &[Two::A, Two::B],
        |&k| k
    ));
    assert!(!names_each_member_once::<Two, Two>(
        &[Two::A, Two::A],
        |&k| k
    ));
}
