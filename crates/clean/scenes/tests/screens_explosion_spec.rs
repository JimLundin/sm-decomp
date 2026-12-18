const SPEC: &str = include_str!("../../../../docs/behaviours/screens-explosion.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let mut cited = vector_file::spec::cited(&vector_file::read("screens-explosion")?)?;
    cited.extend(vector_file::spec::cited(&vector_file::read(
        "screens-explosion-entry",
    )?)?);
    vector_file::spec::check(SPEC, &cited)
}
