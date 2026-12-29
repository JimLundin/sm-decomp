use crate::rom::{TestPatch, blank_image};
use data::assets::start::{Flip, Look, Picture};

use super::{
    BLANK, DIAGONAL, DIGITS, EMPTY_TANK, FULL_TANK, GRAPPLE_BEAM_ICON, HudPictures, ItemIcons,
    Lorom, MAP_BLANK, MISSILES_ICON, POWER_BOMBS_ICON, RESERVE_SIGN, RomAddress, SCOPE_ICON_ADDR,
    SUPER_MISSILES_ICON, load,
};

fn put(address: RomAddress, words: &[u16]) -> TestPatch {
    TestPatch::words(address, words)
}

fn tilemap_word(number: u16, flip: Flip) -> u16 {
    number | 0x3C00 | if flip == Flip::Across { 0x4000 } else { 0 }
}

fn look(number: u16, flip: Flip) -> Look {
    Look {
        picture: Picture::new(number).unwrap(),
        flip,
    }
}

fn run(first: u16, count: u16) -> Vec<u16> {
    (0..count)
        .map(|k| {
            tilemap_word(
                first.wrapping_add(k),
                if k % 2 == 1 { Flip::Across } else { Flip::None },
            )
        })
        .collect()
}

fn pair(first: u16) -> [Look; 2] {
    [
        look(first, Flip::None),
        look(first.wrapping_add(1), Flip::Across),
    ]
}

fn two_by_two(first: u16) -> [[Look; 2]; 2] {
    [pair(first), pair(first.wrapping_add(2))]
}

fn hud_image() -> Vec<u8> {
    blank_image(
        0x9_0000,
        &[
            put(BLANK, &[tilemap_word(0x101, Flip::None)]),
            put(DIGITS, &run(0x110, 10)),
            put(FULL_TANK, &[tilemap_word(0x121, Flip::None)]),
            put(EMPTY_TANK, &[tilemap_word(0x122, Flip::Across)]),
            put(RESERVE_SIGN, &run(0x130, 6)),
            put(MISSILES_ICON, &run(0x140, 6)),
            put(SUPER_MISSILES_ICON, &run(0x150, 4)),
            put(POWER_BOMBS_ICON, &run(0x160, 4)),
            put(GRAPPLE_BEAM_ICON, &run(0x170, 4)),
            put(SCOPE_ICON_ADDR, &run(0x180, 4)),
            put(MAP_BLANK, &[tilemap_word(0x191, Flip::None)]),
            put(DIAGONAL, &[tilemap_word(0x192, Flip::None)]),
        ],
    )
}

#[test]
fn each_picture_is_read_from_its_table() {
    let image = hud_image();
    let pictures = load(Lorom::new(&image)).unwrap();
    assert_eq!(
        pictures,
        HudPictures {
            blank: Picture::new(0x101).unwrap(),
            digits: core::array::from_fn(|d| {
                let distance = u16::try_from(d).unwrap();
                look(
                    0x110_u16.wrapping_add(distance),
                    if distance % 2 == 1 {
                        Flip::Across
                    } else {
                        Flip::None
                    },
                )
            }),
            full_tank: look(0x121, Flip::None),
            empty_tank: look(0x122, Flip::Across),
            reserve_sign: [pair(0x130), pair(0x132), pair(0x134)],
            icons: ItemIcons {
                missiles: [
                    [
                        look(0x140, Flip::None),
                        look(0x141, Flip::Across),
                        look(0x142, Flip::None)
                    ],
                    [
                        look(0x143, Flip::Across),
                        look(0x144, Flip::None),
                        look(0x145, Flip::Across)
                    ],
                ],
                other: [0x150, 0x160, 0x170, 0x180].map(two_by_two),
            },
            map_blank: look(0x191, Flip::None),
            diagonal: Picture::new(0x192).unwrap(),
        }
    );
}

#[test]
fn a_word_keeps_its_flips_and_drops_its_colours() {
    let image = blank_image(0x9_0000, &[put(MAP_BLANK, &[0xDD5A])]);
    let pictures = load(Lorom::new(&image)).unwrap();
    assert_eq!(
        pictures.map_blank,
        Look {
            picture: Picture::new(0x15A).unwrap(),
            flip: Flip::Both,
        }
    );
}

#[test]
fn a_short_image_is_refused() {
    assert_ne!(load(Lorom::new(&[0; 0x100])).err(), None);
}
