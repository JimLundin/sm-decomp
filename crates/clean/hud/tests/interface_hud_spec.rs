const SPEC: &str = include_str!("../../../../docs/behaviours/interface-hud.md");

#[test]
fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
    let mut cited = Vec::new();
    for domain in ["interface-hud", "sprite-owner-append"] {
        let mut names = vector_file::spec::cited(&vector_file::read(domain)?)?;
        names.retain(|name| name != "SpriteOwnersShareTheNextSlot");
        cited.extend(names);
    }
    vector_file::spec::check(SPEC, &cited)
}
