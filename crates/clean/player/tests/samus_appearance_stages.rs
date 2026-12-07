#![cfg(test)]

use enum_map::{Enum, EnumMap};
use player::appearance::BoostStage;

fn members<K: Enum>() -> Vec<K> {
    EnumMap::<K, ()>::default()
        .into_iter()
        .map(|(member, ())| member)
        .collect()
}

#[test]
fn the_stages_name_every_stage_once_in_order() {
    assert_eq!(
        BoostStage::ALL.to_vec(),
        members::<BoostStage>(),
        "expected every stage once, in the order they go up"
    );
}
