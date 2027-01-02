use super::install;

use data::cache::{self, Fault};
#[test]
#[ignore = "player ROM"]
fn pinned_rom_installation_reads_back_and_replaces_a_damaged_cache() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("cache").join("test.sm-content");
    let rom = crate::rom::required_rom();
    let assets = crate::content(&rom).unwrap().content;
    install(&rom, &file).unwrap();
    let loaded = cache::decode(
        content_cache::CARTRIDGE,
        &content_cache::read_base(&file).unwrap(),
    )
    .unwrap();
    assert!(
        assets == loaded,
        "the installed cache reads back the imported content"
    );

    let bytes = std::fs::read(&file).unwrap();
    let (&last, body) = bytes.split_last().unwrap();
    let damaged: Vec<u8> = body.iter().copied().chain([last ^ 1]).collect();
    std::fs::write(&file, &damaged).unwrap();
    assert_eq!(
        cache::decode(
            content_cache::CARTRIDGE,
            &content_cache::read_base(&file).unwrap()
        )
        .err(),
        Some(Fault::Fingerprint)
    );
    std::fs::write(&file, body).unwrap();
    assert_eq!(
        cache::decode(
            content_cache::CARTRIDGE,
            &content_cache::read_base(&file).unwrap()
        )
        .err(),
        Some(Fault::Decode(canonical::DecodeError::UnexpectedEnd))
    );
    install(&rom, &file).unwrap();
    assert!(
        cache::decode(
            content_cache::CARTRIDGE,
            &content_cache::read_base(&file).unwrap()
        )
        .unwrap()
            == loaded,
        "reinstalling replaces the damaged cache"
    );
}
