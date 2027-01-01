use super::{Scene, import};
use crate::reader::{Refused, Why};
use crate::rom::{Lorom, TestPatch, blank_image, patched_image};
use data::assets::flight::{Drifter, Keystroke, LabelPlace, SpriteWrap, TypedLetter, VortexLook};
use types::program::{Frames, Step, StepIndex};

struct Image {
    bytes: Vec<u8>,
}

impl Image {
    fn new() -> Self {
        Self {
            bytes: blank_image(0x68000, &[]),
        }
    }

    fn put(&mut self, bank: u8, offset: u16, bytes: &[u8]) {
        self.bytes = patched_image(
            &self.bytes,
            &[TestPatch::at(
                crate::rom::RomAddress::new(bank, offset),
                bytes,
            )],
        );
    }

    fn load(&mut self, offset: u16, value: u16) {
        let [low, high] = value.to_le_bytes();
        self.put(0x8b, offset, &[0xa9, low, high]);
    }
}

struct LoadWord {
    instruction: u16,
    value: u16,
}

struct DriftInstructions {
    advance: u16,
    mask: u16,
}

const LOAD_WORDS: [LoadWord; 12] = [
    LoadWord {
        instruction: 0xbd82,
        value: (-7_i16).cast_unsigned(),
    },
    LoadWord {
        instruction: 0xbd8a,
        value: 39,
    },
    LoadWord {
        instruction: 0xbd92,
        value: 0xfff0,
    },
    LoadWord {
        instruction: 0xbd98,
        value: 0x0010,
    },
    LoadWord {
        instruction: 0xbd9e,
        value: 0x0040,
    },
    LoadWord {
        instruction: 0xbda4,
        value: 0x0300,
    },
    LoadWord {
        instruction: 0xbe83,
        value: 0xff00,
    },
    LoadWord {
        instruction: 0xbe89,
        value: 0x0020,
    },
    LoadWord {
        instruction: 0xbe8f,
        value: 0x0030,
    },
    LoadWord {
        instruction: 0xbe29,
        value: 0x0001,
    },
    LoadWord {
        instruction: 0xbe2f,
        value: 0x0002,
    },
    LoadWord {
        instruction: 0xbe35,
        value: 0x0080,
    },
];

const DRIFT_INSTRUCTIONS: [DriftInstructions; 3] = [
    DriftInstructions {
        advance: 0xbf38,
        mask: 0xbf45,
    },
    DriftInstructions {
        advance: 0xbf62,
        mask: 0xbf6f,
    },
    DriftInstructions {
        advance: 0xbf8c,
        mask: 0xbf99,
    },
];

fn put_sprite_art(image: &mut Image) {
    image.put(0x8b, 0xcf69 + 4, &[0x00, 0x90]);
    image.put(
        0x8c,
        0x9000,
        &[
            0x05, 0x00, 0x03, 0x04, 0x00, 0x91, 0x96, 0xc0, 0x09, 0x00, 0x00, 0x00, 0x00, 0x91,
            0x07, 0x00, 0x00, 0x00, 0x10, 0x91, 0xa2, 0xc0,
        ],
    );
    image.put(0x8c, 0x9100, &[0xb7, 0x88, 0x01, 0x01, 0xef, 0x21]);
    image.put(0x8c, 0x9110, &[0x49, 0x88]);
    for list in [0xcda3_u16, 0xce4b, 0xcc47, 0xcc4f, 0xcc57] {
        image.put(0x8b, list.wrapping_add(2), &[0x00, 0xa0]);
    }
    image.put(0x8b, 0xcc57, &[0x02, 0x00]);
    image.put(
        0x8b,
        0xcc5b,
        &[0x03, 0x00, 0x00, 0xa0, 0xbc, 0x94, 0x57, 0xcc],
    );
    image.put(0x8c, 0xa000, &[0x01, 0x00, 0xfe, 0x01, 0xfd, 0x10, 0x00]);
    for palette in [0xbe95, 0xbf2e, 0xbf58, 0xbf82, 0xbfbf, 0xbeae] {
        image.load(palette, 0x0200);
    }
}

fn scene() -> Image {
    let mut image = Image::new();
    for LoadWord { instruction, value } in LOAD_WORDS {
        image.load(instruction, value);
    }
    for offset in [0xbf22, 0xbf28, 0xbf4c, 0xbf52, 0xbf76, 0xbf7c] {
        image.load(offset, 0x0011);
    }
    for offset in [0xbfb3, 0xbfb9, 0xbea2, 0xbea8] {
        image.load(offset, 0x0022);
    }
    for DriftInstructions { advance, mask } in DRIFT_INSTRUCTIONS {
        image.put(0x8b, advance, &[0x18, 0x69, 0x00, 0x01]);
        image.put(0x8b, mask, &[0x29, 0xff, 0x01]);
    }
    image.put(0x8b, 0xbfc9, &[0x38, 0xe9, 0x00, 0x02]);
    image.put(0x8b, 0xbfd6, &[0x9d]);
    put_sprite_art(&mut image);
    image
}

fn check_vortex(scene: &Scene) {
    assert_eq!(
        scene.vortex.0,
        [
            Step::Show {
                shows: VortexLook::First,
                hold: Frames::new(2).unwrap()
            },
            Step::Show {
                shows: VortexLook::Second,
                hold: Frames::new(3).unwrap()
            },
            Step::Goto(StepIndex(0)),
        ]
    );
    let first = scene.looks.vortex[VortexLook::Second].pieces().first();
    assert_eq!(
        first.map(|piece| (piece.offset.x(), piece.offset.y())),
        Some((-2, -3))
    );
}

#[test]
fn the_scene_is_read_where_its_code_holds_it() {
    let image = scene();
    let scene = import(Lorom::new(&image.bytes)).unwrap();
    assert_eq!((scene.origin.x, scene.origin.y), (-7, 39));
    assert_eq!((scene.setup.plane.x, scene.setup.plane.y), (-16, 16));
    assert_eq!((scene.setup.angle.0, scene.setup.zoom.get()), (0x40, 0x300));
    assert_eq!(scene.setup.speed.0, -256);
    assert_eq!((scene.turn.plane.x, scene.turn.angle.0), (1, 0x80));
    let station = scene.turn.sprites[Drifter::Station].unwrap();
    assert_eq!((station.place.x, station.drift.0), (0x11, 0x100));
    assert_eq!(station.wrap, SpriteWrap::Wraps);
    let vortex = scene.turn.vortex.unwrap();
    assert_eq!((vortex.drift.0, vortex.wrap), (-0x200, SpriteWrap::RunsOn));
    assert_eq!(
        scene.label.steps(),
        [
            Step::Show {
                shows: Keystroke::Letter(TypedLetter {
                    letter: 'A',
                    place: LabelPlace { column: 3, row: 4 },
                }),
                hold: Frames::new(5).unwrap(),
            },
            Step::Show {
                shows: Keystroke::Pause,
                hold: Frames::new(7).unwrap(),
            },
            Step::End,
        ],
        "the first step types a letter"
    );
    check_vortex(&scene);
}

#[test]
fn other_code_where_a_placement_is_read_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0xbe35, &[0xea]);
    assert_eq!(
        import(Lorom::new(&image.bytes)).err(),
        Some(Refused::new("Ceres flight turn", Why::Unknown))
    );
}

#[test]
fn other_code_after_a_drift_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0xbfd6, &[0xea]);
    assert_eq!(
        import(Lorom::new(&image.bytes)).err(),
        Some(Refused::new("Ceres flight vortex", Why::Unknown))
    );
}

#[test]
fn a_step_that_holds_for_no_frames_is_refused() {
    let mut image = scene();
    image.put(0x8c, 0x9000, &[0x00, 0x00]);
    assert_eq!(
        import(Lorom::new(&image.bytes)),
        Err(Refused::new("Ceres flight label", Why::Range))
    );
}

#[test]
fn the_vortex_program_refuses_a_zero_hold_or_wrong_loop_target() {
    for (offset, value, why) in [(0xcc5b, 0_u16, Why::Range), (0xcc61, 0xcc5b, Why::Layout)] {
        let mut image = scene();
        image.put(0x8b, offset, &value.to_le_bytes());
        assert_eq!(
            import(Lorom::new(&image.bytes)).err(),
            Some(Refused::new("Ceres flight vortex program", why))
        );
    }
}

#[test]
fn repeated_letters_keep_one_styled_cell_and_refuse_conflicting_drawings() {
    let mut image = scene();
    image.put(0x8c, 0x9110, &[0xb7, 0x88, 0x01, 0x01, 0xef, 0x21]);
    let mut letters = super::LetterCells::new();
    let _ = super::read_scene(Lorom::new(&image.bytes), &mut letters).unwrap();
    assert_eq!(letters.len(), 1);
    assert_eq!(letters.get(&'A').unwrap().tilemap_word(), 0x21ef);
    image.put(0x8c, 0x9115, &[0x61]);
    assert_eq!(
        import(Lorom::new(&image.bytes)).err(),
        Some(Refused::new("Ceres flight label", Why::Layout))
    );
}
