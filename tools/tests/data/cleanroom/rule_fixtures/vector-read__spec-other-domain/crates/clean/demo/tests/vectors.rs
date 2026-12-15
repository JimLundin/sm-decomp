#[test]
fn cited() {
    let file = vector_file::read("world-doors").unwrap_or_default();
    assert!(vector_file::spec::cited(&file).is_ok());
}
