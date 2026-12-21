const SPEC: &str = include_str!("../../../../docs/behaviours/game/room-stage-order.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let cited = vector_file::spec::cited(&vector_file::read("room-stage-order")?)?;
    vector_file::spec::check(SPEC, &cited)
}
