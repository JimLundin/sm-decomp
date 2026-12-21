use super::install;
use crate::rom::{Rom, test_rom_path};
use data::cache::{self, Fault};
#[test]
#[ignore = "player ROM"]
fn pinned_rom_installation_reads_back_and_replaces_a_damaged_cache() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("cache").join("test.sm-content");
    let rom = Rom::new(std::fs::read(test_rom_path()).unwrap()).unwrap();
    let (assets, _) = crate::content(&rom).unwrap();
    install(&rom, &file).unwrap();
    let loaded = cache::load(&file).unwrap();
    assert!(assets.eq(&loaded));

    let mut bytes = std::fs::read(&file).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    std::fs::write(&file, &bytes).unwrap();
    assert_eq!(cache::load(&file).err(), Some(Fault::Fingerprint));
    bytes.pop().unwrap();
    std::fs::write(&file, &bytes).unwrap();
    assert!(matches!(cache::load(&file), Err(Fault::Decode(_))));
    install(&rom, &file).unwrap();
    assert!(cache::load(&file).unwrap().eq(&loaded));
}
