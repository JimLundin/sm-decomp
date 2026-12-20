use super::{PICTURES, import};
use crate::rom::Rom;

#[test]
#[ignore = "player ROM"]
fn native_flyby_imports_with_complete_path_and_art() {
    let path = std::env::var_os("SM_ROM").unwrap();
    let image = Rom::new(std::fs::read(path).unwrap()).unwrap();
    let flyby = import(image.lorom()).unwrap();
    assert_eq!(flyby.path.len(), PICTURES);
    assert!(flyby.art.baby.iter().all(|look| look.len() == 2));
    assert!(flyby.art.wings.iter().all(|look| look.len() == 6));
}
