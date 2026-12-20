use super::{RidleyLook, import};
use crate::rom::Rom;

#[test]
#[ignore = "player ROM"]
fn imports_ordinary_ridley_art() {
    let rom = Rom::new(std::fs::read(crate::rom::test_rom_path()).unwrap()).unwrap();
    let art = import(rom.lorom()).unwrap();
    for (look, total) in [
        (RidleyLook::Rest, 26),
        (RidleyLook::Open, 27),
        (RidleyLook::Wide, 29),
        (RidleyLook::TakeOff1, 25),
        (RidleyLook::TakeOff2, 25),
    ] {
        let parts = &art.ordinary.bodies[look];
        assert_eq!(
            parts
                .iter()
                .map(|part| part.figure.pieces().len())
                .sum::<usize>(),
            total
        );
        for side in [parts, &art.right[look]] {
            assert_eq!(side.len(), 4);
            assert_eq!(
                side.iter()
                    .map(|part| part.figure.contact_boxes().len())
                    .sum::<usize>(),
                5
            );
        }
    }
    assert_eq!(art.front.len(), 1);
    assert_eq!(art.front[0].figure.contact_boxes().len(), 2);
    assert!(art.ordinary.body_reactions.is_some());
    assert_eq!(art.ordinary.door.pieces().len(), 8);
}
