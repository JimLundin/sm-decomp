const SPEC: &str = include_str!("../../../../docs/behaviours/sprite-draw-list.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let mut cited = vector_file::spec::cited(&vector_file::read("sprite-draw-list")?)?;
    let mut owner_cited = vector_file::spec::cited(&vector_file::read("sprite-owner-append")?)?;
    owner_cited.retain(|name| name != "CountdownInTheSharedPicture");
    cited.extend(owner_cited);
    vector_file::spec::check(SPEC, &cited)
}
