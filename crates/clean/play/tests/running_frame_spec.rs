const SPEC: &str = include_str!("../../../../docs/behaviours/game/running-frame.md");
const POPULATION_SPEC: &str =
    include_str!("../../../../docs/behaviours/game/population-schedule.md");
const PASSAGE_JUMP_SPEC: &str =
    include_str!("../../../../docs/behaviours/game/passage-jump-history.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let running = vector_file::read("running-frame")?;
    let population = vector_file::read("population-schedule")?;
    let passage_jump = vector_file::read("passage-jump-history")?;
    vector_file::spec::check(SPEC, &vector_file::spec::cited(&running)?)?;
    vector_file::spec::check(POPULATION_SPEC, &vector_file::spec::cited(&population)?)?;
    vector_file::spec::check(PASSAGE_JUMP_SPEC, &vector_file::spec::cited(&passage_jump)?)
}
