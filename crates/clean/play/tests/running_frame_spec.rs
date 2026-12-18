const SPEC: &str = include_str!("../../../../docs/behaviours/running-frame.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let running = vector_file::read("running-frame")?;
    let population = vector_file::read("population-schedule")?;
    let passage_jump = vector_file::read("passage-jump-history")?;
    let mut cited = vector_file::spec::cited(&running)?;
    cited.extend(vector_file::spec::cited(&population)?);
    cited.extend(vector_file::spec::cited(&passage_jump)?);
    vector_file::spec::check(SPEC, &cited)
}
