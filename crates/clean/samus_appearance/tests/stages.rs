//! The stages are numbered as the spec numbers them.

#![cfg(test)]

use enum_map::{Enum, EnumMap};
use types::BoostStage;

/// Every member of the enum `K`, in its order.
fn members<K: Enum>() -> Vec<K> {
    EnumMap::<K, ()>::default()
        .into_iter()
        .map(|(member, ())| member)
        .collect()
}

/// The stages numbered 0 to 4 (`BoostStage::ALL`, by which the vectors number them) name every
/// stage once, in the order the stages go up.
#[test]
fn the_stages_name_every_stage_once_in_order() {
    assert_eq!(
        BoostStage::ALL.to_vec(),
        members::<BoostStage>(),
        "expected every stage once, in the order they go up"
    );
}
