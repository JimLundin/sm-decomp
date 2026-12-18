const SPEC: &str = include_str!("../../../../docs/behaviours/sprite-draw-list.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let mut cited = Vec::new();
    for domain in ["sprite-draw-list", "sprite-owner-append"] {
        cited.extend(vector_file::spec::cited(&vector_file::read(domain)?)?);
    }
    vector_file::spec::check(SPEC, &cited)
}
