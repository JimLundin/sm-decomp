// The spec check reads its entries from the spec and the names its own domain's vectors cite.
const SPEC: &str = include_str!("../../../../docs/behaviours/game/demo.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let cited = vector_file::spec::cited(&vector_file::read("demo")?)?;
    vector_file::spec::check(SPEC, &cited)
}

#[test]
fn the_spec_has_entries() -> Result<(), String> {
    assert!(!vector_file::spec::entries(SPEC)?.is_empty());
    Ok(())
}
