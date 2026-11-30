use super::{import, room};
use crate::reader::{Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::intro::{Cue, GridSize, Picture, Shows, Step, StepAt, TextPlace};
use data::level::Block;

struct Image(Vec<u8>);

impl Image {
    fn put(&mut self, bank: u8, offset: u16, words: &[u16]) {
        let at = Lorom::new(&self.0)
            .file_offset(RomAddress::new(bank, offset))
            .unwrap();
        let bytes = words.iter().flat_map(|word| word.to_le_bytes());
        self.0[at..]
            .iter_mut()
            .zip(bytes)
            .for_each(|(to, from)| *to = from);
    }
}

fn scene() -> Image {
    let mut image = Image(vec![0; 0x68000]);
    for (header, list) in [
        (0xcf43, 0x9200),
        (0xcf49, 0x9250),
        (0xcf4f, 0x9100),
        (0xcf55, 0x9100),
        (0xce65, 0x9000),
        (0xcf5b, 0x9000),
        (0xcf61, 0x9100),
        (0xcf67, 0x9100),
        (0xce6b, 0x9000),
        (0xce71, 0x9100),
    ] {
        image.put(0x8b, header, &[list]);
    }
    image.put(
        0x8c,
        0x9000,
        &[0xb19b, 1, 0x0101, 0xd683, 5, 0x0403, 0xd68b, 0xb1b3, 0x9698],
    );
    image.put(0x8c, 0x9250, &[0xae79, 1, 0x0101, 0xd683, 0xae91, 0x9698]);
    image.put(0x8c, 0xd683, &[0x8849]);
    image.put(0x8c, 0x9200, &[0xae43, 1, 0x0101, 0xd683, 0xae5b, 0x9698]);
    image.put(0x8c, 0xd68b, &[0x884d, 0x0101, 0x2001]);
    image.put(0x8c, 0x9100, &[0x80, 0x0d11, 0xd781, 0x971e, 0x9100]);
    image.put(0x8c, 0xd613, &[0x40, 0x0d11, 0xd781, 0x971e, 0xd613]);
    image.put(0x8c, 0xd781, &[0x88fd]);
    image.put(
        0x8b,
        0x9000,
        &[
            0x94d6, 3, 10, 0x8d53, 10, 0x8d5a, 0x94c3, 0x9004, 0xb34e, 10, 0x8d61, 0x94bc, 0x9012,
        ],
    );
    image.put(0x8b, 0x9100, &[5, 0x8d68, 5, 0, 0x94bc, 0x9100]);
    image.put(0x8b, 0xcc03, &[5, 0x8d68, 0x94bc, 0xcc03]);
    image
}

#[test]
fn the_scripts_are_read_from_their_lists() {
    let image = scene();
    let scene = import(Lorom::new(&image.0)).unwrap();
    let places = super::list_places(Lorom::new(&image.0)).unwrap();
    assert_eq!(
        scene.page_five,
        [
            Step::Show {
                shows: Shows::Nothing,
                hold: 1
            },
            Step::Show {
                shows: Shows::Letter {
                    glyph: 'B',
                    at: TextPlace { column: 3, row: 4 }
                },
                hold: 5
            },
            Step::Cue(Cue::WaitForPress),
            Step::End,
        ]
    );
    assert_eq!(scene.baby.get(2), Some(&Step::Repeat { from: 0, times: 3 }));
    assert_eq!(scene.baby.get(3), Some(&Step::Cue(Cue::PageFive)));
    assert_eq!(scene.baby.get(5), Some(&Step::Back(4)));
    assert_eq!(
        scene.caret_steady.get(1),
        Some(&Step::Show {
            shows: Shows::Nothing,
            hold: 5
        })
    );
    assert_eq!(
        scene.eyes_staring.first(),
        Some(&Step::Show {
            shows: Shows::Picture(Picture::EyesOpen),
            hold: 0x40
        })
    );
    assert_eq!(
        scene.page_one,
        [
            Step::Show {
                shows: Shows::Nothing,
                hold: 1
            },
            Step::Cue(Cue::WaitForPressThenFight),
            Step::End,
        ]
    );
    let [page_one, _, _, _, page_five, _] = &places.pages;
    assert_eq!(page_one.step_at(0x9208), Some(StepAt::Step(0)));
    assert_eq!(page_five.step_at(0x9000), Some(StepAt::Start));
    assert_eq!(page_five.step_at(0x9008), Some(StepAt::Step(0)));
    assert_eq!(page_five.step_at(0x900e), Some(StepAt::Step(1)));
    assert_eq!(places.baby.step_at(0x9016), Some(StepAt::Step(4)));
    assert_eq!(scene.text.len(), 38);
}

#[test]
fn an_instruction_the_intro_does_not_use_is_refused() {
    let mut image = scene();
    image.put(0x8c, 0x9000, &[0xb19c]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro page five", Why::Unknown)
    ));
}

#[test]
fn a_room_load_outside_its_grid_is_refused() {
    let size = |columns, rows| GridSize { columns, rows };
    let cells = |count| vec![Block::default(); count];
    assert!(room("test room", size(16, 16), cells(16 * 14)).is_ok());
    assert!(room("test room", size(32, 16), cells(32 * 16)).is_ok());
    for (size, count) in [
        (size(16, 16), 16 * 14 + 1),
        (size(16, 2), 16 * 3),
        (size(32, 17), 32 * 17),
        (size(0, 16), 0),
    ] {
        assert_eq!(
            room("test room", size, cells(count)),
            Err(Refused::new("test room", Why::Layout))
        );
    }
}

#[test]
fn a_repeat_with_no_count_set_ahead_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0x9000, &[0x94c3]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Layout)
    ));
}

#[test]
fn a_show_with_zero_hold_is_refused() {
    let mut image = scene();
    image.put(0x8c, 0x9002, &[0]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro page five", Why::Range)
    ));
}

#[test]
fn a_repeat_with_zero_count_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0x9002, &[0]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Range)
    ));
}

#[test]
fn nested_repeat_counts_are_refused() {
    let mut image = scene();
    image.put(
        0x8b,
        0x9000,
        &[
            0x94d6, 3, 10, 0x8d53, 0x94d6, 2, 10, 0x8d5a, 0x94c3, 0x900c, 0x94c3, 0x9004, 0x94bc,
            0x9004,
        ],
    );
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Layout)
    ));
    image.put(0x8b, 0x9014, &[0x94bc, 0x9004]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Layout)
    ));
}

#[test]
fn a_repeat_count_is_consumed_once() {
    let mut image = scene();
    image.put(
        0x8b,
        0x9000,
        &[
            0x94d6, 3, 10, 0x8d53, 0x94c3, 0x9004, 10, 0x8d5a, 0x94c3, 0x900c, 0x94bc, 0x9004,
        ],
    );
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Layout)
    ));
}

#[test]
fn an_unbounded_walk_of_only_signals_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0x9000, &[10, 0x8d53, 0xb34e, 0x94bc, 0x9004]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Layout)
    ));
}

#[test]
fn a_repeat_can_reach_a_hold_before_its_enclosing_loop() {
    let mut image = scene();
    image.put(
        0x8b,
        0x9000,
        &[
            0x94d6, 2, 10, 0x8d53, 0xb34e, 0x94c3, 0x9004, 0x94bc, 0x9008,
        ],
    );
    assert!(import(Lorom::new(&image.0)).is_ok());
    image.put(0x8b, 0x9002, &[1]);
    assert!(matches!(
        import(Lorom::new(&image.0)),
        Err(error) if error == Refused::new("intro baby", Why::Layout)
    ));
}
