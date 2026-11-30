use super::import;
use crate::rom::Rom;

#[test]
#[ignore = "player ROM"]
fn imports_ordinary_ridley_art() {
    let path = std::env::var_os("SM_ROM").unwrap();
    let rom = Rom::new(std::fs::read(path).unwrap()).unwrap();
    let art = import(rom.lorom()).unwrap();
    for (maps, total) in [
        (art.left.rest, 26),
        (art.left.open, 27),
        (art.left.wide, 29),
        (art.left.takeoff1, 25),
        (art.left.takeoff2, 25),
    ] {
        assert_eq!(
            maps.iter().map(|map| map.pieces.len()).sum::<usize>(),
            total
        );
    }
    assert_eq!(art.attached_door.entries.len(), 8);
}
