use super::{import, room};
use crate::reader::{Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::intro::GridSize;
use data::level::Block;
use scenes::intro::state::{
    BabyScript, CaretScript, EyesScript, Letter, PageScript, PictureName, Shows, Signal, TextPlace,
};
use types::program::{At, Frames, Step, StepIndex, Times};

struct Image(Vec<u8>);

impl Image {
    fn put(&mut self, bank: u8, offset: u16, words: &[u16]) {
        let at = Lorom::new(&self.0)
            .file_offset(RomAddress::new(bank, offset))
            .unwrap();
        let bytes = words.iter().flat_map(|word| word.to_le_bytes());
        for (to, from) in self.0[at..].iter_mut().zip(bytes) {
            *to = from;
        }
    }
}

struct ListLink {
    header: u16,
    list: u16,
}

const LIST_LINKS: [ListLink; 10] = [
    ListLink {
        header: 0xcf43,
        list: 0x9200,
    },
    ListLink {
        header: 0xcf49,
        list: 0x9250,
    },
    ListLink {
        header: 0xcf4f,
        list: 0x9100,
    },
    ListLink {
        header: 0xcf55,
        list: 0x9100,
    },
    ListLink {
        header: 0xce65,
        list: 0x9000,
    },
    ListLink {
        header: 0xcf5b,
        list: 0x9000,
    },
    ListLink {
        header: 0xcf61,
        list: 0x9100,
    },
    ListLink {
        header: 0xcf67,
        list: 0x9100,
    },
    ListLink {
        header: 0xce6b,
        list: 0x9000,
    },
    ListLink {
        header: 0xce71,
        list: 0x9100,
    },
];

fn scene() -> Image {
    let mut image = Image(vec![0; 0x68000]);
    for ListLink { header, list } in LIST_LINKS {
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
    let scene = import(Lorom::new(&image.0)).unwrap().scene;
    let places = super::list_places(Lorom::new(&image.0)).unwrap();
    assert_eq!(
        scene.pages[PageScript::Five].0,
        [
            Step::Show {
                shows: Shows::Nothing,
                hold: Frames::new(1).unwrap()
            },
            Step::Show {
                shows: Shows::Text(Letter {
                    glyph: 'B',
                    at: TextPlace { column: 3, row: 4 }
                }),
                hold: Frames::new(5).unwrap()
            },
            Step::Signal(Signal::WaitForPress),
            Step::End,
        ]
    );
    assert_eq!(
        scene.baby[BabyScript::Examination].0.get(2),
        Some(&Step::Repeat {
            from: StepIndex(0),
            times: Times::new(3).unwrap()
        })
    );
    assert_eq!(
        scene.baby[BabyScript::Examination].0.get(3),
        Some(&Step::Signal(Signal::PageFive))
    );
    assert_eq!(
        scene.baby[BabyScript::Examination].0.get(5),
        Some(&Step::Goto(StepIndex(4)))
    );
    assert_eq!(
        scene.caret[CaretScript::Steady].0.get(1),
        Some(&Step::Show {
            shows: Shows::Nothing,
            hold: Frames::new(5).unwrap()
        })
    );
    assert_eq!(
        scene.eyes[EyesScript::Staring].0.first(),
        Some(&Step::Show {
            shows: Shows::Image(PictureName("EyesOpen".into())),
            hold: Frames::new(0x40).unwrap()
        })
    );
    assert_eq!(
        scene.pages[PageScript::One].0,
        [
            Step::Show {
                shows: Shows::Nothing,
                hold: Frames::new(1).unwrap()
            },
            Step::Signal(Signal::WaitForPressThenFight),
            Step::End,
        ]
    );
    let [page_one, _, _, _, page_five, _] = &places.pages;
    assert_eq!(page_one.step_at(0x9208), Some(At::On(StepIndex(0))));
    assert_eq!(page_five.step_at(0x9000), Some(At::Before(StepIndex(0))));
    assert_eq!(page_five.step_at(0x9008), Some(At::On(StepIndex(0))));
    assert_eq!(page_five.step_at(0x900e), Some(At::On(StepIndex(1))));
    assert_eq!(places.baby.step_at(0x9016), Some(At::On(StepIndex(4))));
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
    for (extent, count) in [
        (size(16, 16), 16 * 14 + 1),
        (size(16, 2), 16 * 3),
        (size(32, 17), 32 * 17),
        (size(0, 16), 0),
    ] {
        assert_eq!(
            room("test room", extent, cells(count)),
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
