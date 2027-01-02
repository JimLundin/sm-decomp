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
        assets.eq(&loaded),
        "the installed cache reads back the imported content"
    );

    check_damaged_cache(&file);
    install(&rom, &file).unwrap();
    assert!(
        cache::decode(
            content_cache::CARTRIDGE,
            &content_cache::read_base(&file).unwrap()
        )
        .unwrap()
        .eq(&loaded),
        "reinstalling replaces the damaged cache"
    );
}

fn check_damaged_cache(file: &std::path::Path) {
    let bytes = std::fs::read(file).unwrap();
    let (&last, body) = bytes.split_last().unwrap();
    let damaged: Vec<u8> = body.iter().copied().chain([last ^ 1]).collect();
    std::fs::write(file, &damaged).unwrap();
    assert_eq!(
        cache::decode(
            content_cache::CARTRIDGE,
            &content_cache::read_base(file).unwrap()
        )
        .err(),
        Some(Fault::Fingerprint)
    );
    std::fs::write(file, body).unwrap();
    assert_eq!(
        cache::decode(
            content_cache::CARTRIDGE,
            &content_cache::read_base(file).unwrap()
        )
        .err(),
        Some(Fault::Decode(canonical::DecodeError::UnexpectedEnd))
    );
}

#[test]
#[ignore = "player ROM supplies the original start places"]
fn crateria_start_can_name_a_room_outside_the_imported_world() {
    let cartridge = crate::rom::required_rom();
    let content = crate::content(&cartridge).unwrap().content;
    let start = content
        .rooms
        .starts
        .places()
        .iter()
        .find(|row| {
            row.key.area == data::room::Area::Crateria
                && matches!(row.value.room, Some(room) if content.rooms.world.room(room).is_none())
        })
        .unwrap();
    let room = start.value.room.unwrap();
    assert_eq!(
        content
            .rooms
            .world
            .outside_rooms()
            .find(|&outside| outside == room),
        Some(room)
    );
    let wire = data::cache::encode(content_cache::CARTRIDGE, &content).unwrap();
    let decoded = data::cache::decode(content_cache::CARTRIDGE, &wire).unwrap();
    assert_eq!(
        decoded.rooms.starts.places().get(start.key),
        Some(&start.value)
    );
}
