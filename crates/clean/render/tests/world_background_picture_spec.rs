const SPEC: &str = include_str!("../../../../docs/behaviours/world/world-background-picture.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let vectors = vector_file::read("world-background-picture")?;
    vector_file::spec::check(SPEC, &vector_file::spec::cited(&vectors)?)
}
