use super::{PICTURES, import};

#[test]
#[ignore = "player ROM"]
fn native_flyby_imports_with_complete_path_and_art() {
    let image = crate::rom::required_rom();
    let flyby = import(image.lorom()).unwrap();
    assert_eq!(flyby.path.len(), PICTURES);
    assert_eq!(flyby.art.baby.iter().position(|look| look.len() != 2), None);
    assert_eq!(
        flyby.art.wings.iter().position(|look| look.len() != 6),
        None
    );
}
