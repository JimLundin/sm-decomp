const SPEC: &str = include_str!("../../../../docs/behaviours/screens/screens-timeline.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let vectors = vector_file::read("screens-timeline")?;
    vector_file::spec::check(SPEC, &vector_file::spec::cited(&vectors)?)
}
