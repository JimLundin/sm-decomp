const SPEC: &str = include_str!("../../../../docs/behaviours/running-frame.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let mut cited = vector_file::spec::cited(&vector_file::read("running-frame")?)?;
    cited.extend(vector_file::spec::cited(&vector_file::read(
        "population-schedule",
    )?)?);
    cited.extend(vector_file::spec::cited(&vector_file::read(
        "passage-jump-history",
    )?)?);
    vector_file::spec::check(SPEC, &cited)
}
