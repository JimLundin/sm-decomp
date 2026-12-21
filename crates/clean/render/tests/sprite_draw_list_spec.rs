const SPEC: &str = include_str!("../../../../docs/behaviours/game/sprite-draw-list.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let cited = vector_file::spec::cited(&vector_file::read("sprite-draw-list")?)?;
    vector_file::spec::check(SPEC, &cited)
}
