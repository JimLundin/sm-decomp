#![cfg(test)]

use enum_map::EnumMap;
use player::appearance::BoostStage;

fn stages() -> Vec<BoostStage> {
    EnumMap::<BoostStage, ()>::default()
        .into_iter()
        .map(|(member, ())| member)
        .collect()
}

#[test]
fn the_stages_name_every_stage_once_in_order() {
    assert_eq!(
        BoostStage::ALL.to_vec(),
        stages(),
        "expected every stage once, in the order they go up"
    );
}
