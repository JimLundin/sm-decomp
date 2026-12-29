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
    fn bytes(&self) -> &[u8] {
        &self.0
    }

    fn put(&mut self, bank: u8, offset: u16, words: &[u16]) {
        self.0 = crate::rom::patched_image(
            &self.0,
            &[crate::rom::TestPatch::words(
                RomAddress::new(bank, offset),
                words,
            )],
        );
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
    let mut image = Image(crate::rom::blank_image(0x68000, &[]));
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

fn check_scene_scripts(imported: &data::assets::intro::Scene) {
    let scene = &imported.scene;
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
}

fn check_list_places(places: &super::Places) {
    let page_one = places
        .pages
        .iter()
        .find(|row| row.script == PageScript::One)
        .unwrap();
    let page_five = places
        .pages
        .iter()
        .find(|row| row.script == PageScript::Five)
        .unwrap();
    assert_eq!(page_one.step_at(0x9208), Some(At::On(StepIndex(0))));
    assert_eq!(page_five.step_at(0x9000), Some(At::Before(StepIndex(0))));
    assert_eq!(page_five.step_at(0x9008), Some(At::On(StepIndex(0))));
    assert_eq!(page_five.step_at(0x900e), Some(At::On(StepIndex(1))));
    assert_eq!(places.baby.step_at(0x9016), Some(At::On(StepIndex(4))));
}

#[test]
fn the_scripts_are_read_from_their_lists() {
    let image = scene();
    let imported = import(Lorom::new(image.bytes())).unwrap();
    let scene = &imported.scene;
    let places = super::list_places(Lorom::new(image.bytes())).unwrap();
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
    check_scene_scripts(&imported);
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
    check_list_places(&places);
    assert_eq!(scene.text.len(), 38);
}

#[test]
fn an_instruction_the_intro_does_not_use_is_refused() {
    let mut image = scene();
    image.put(0x8c, 0x9000, &[0xb19c]);
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro page five", Why::Unknown))
    );
}

#[test]
fn a_room_load_outside_its_grid_is_refused() {
    let size = |columns, rows| GridSize { columns, rows };
    let cells = |count| std::iter::repeat_n(Block::default(), count).collect::<Vec<Block>>();
    assert_eq!(room("test room", size(16, 16), cells(16 * 14)).err(), None);
    assert_eq!(room("test room", size(32, 16), cells(32 * 16)).err(), None);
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
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro baby", Why::Layout))
    );
}

#[test]
fn a_show_with_zero_hold_is_refused() {
    let mut image = scene();
    image.put(0x8c, 0x9002, &[0]);
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro page five", Why::Range))
    );
}

#[test]
fn a_repeat_with_zero_count_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0x9002, &[0]);
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro baby", Why::Range))
    );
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
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro baby", Why::Layout))
    );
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
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro baby", Why::Layout))
    );
}

#[test]
fn an_unbounded_walk_of_only_signals_is_refused() {
    let mut image = scene();
    image.put(0x8b, 0x9000, &[10, 0x8d53, 0xb34e, 0x94bc, 0x9004]);
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro baby", Why::Layout))
    );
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
    assert_eq!(import(Lorom::new(image.bytes())).err(), None);
    image.put(0x8b, 0x9002, &[1]);
    assert_eq!(
        import(Lorom::new(image.bytes())).err(),
        Some(Refused::new("intro baby", Why::Layout))
    );
}

struct TextList {
    link: ListLink,
    hold: u16,
}

const DISTINCT_LINKS: [TextList; 7] = [
    TextList {
        link: ListLink {
            header: 0xcf43,
            list: 0x9300,
        },
        hold: 11,
    },
    TextList {
        link: ListLink {
            header: 0xcf49,
            list: 0x9310,
        },
        hold: 27,
    },
    TextList {
        link: ListLink {
            header: 0xcf4f,
            list: 0x9320,
        },
        hold: 43,
    },
    TextList {
        link: ListLink {
            header: 0xcf55,
            list: 0x9330,
        },
        hold: 59,
    },
    TextList {
        link: ListLink {
            header: 0xcf5b,
            list: 0x9340,
        },
        hold: 75,
    },
    TextList {
        link: ListLink {
            header: 0xcf61,
            list: 0x9350,
        },
        hold: 91,
    },
    TextList {
        link: ListLink {
            header: 0xcf67,
            list: 0x9360,
        },
        hold: 107,
    },
];

fn distinct_script_roles() -> Image {
    let mut image = scene();
    for TextList {
        link: ListLink { header, list },
        hold,
    } in DISTINCT_LINKS
    {
        image.put(0x8b, header, &[list]);
        image.put(0x8c, list, &[hold, 0, 0xd683, 0x9698]);
    }
    image.put(0x8c, 0xd613, &[18, 0, 0xd683, 0x9698]);
    image.put(0x8b, 0xce71, &[0x9380]);
    image.put(0x8b, 0x9380, &[19, 0, 0x94bc, 0x9380]);
    image.put(0x8b, 0xcc03, &[20, 0, 0x94bc, 0xcc03]);
    image
}

#[test]
fn each_role_keeps_its_own_locations() {
    let image = distinct_script_roles();
    let rom = Lorom::new(image.bytes());
    let places = super::import_with_places(rom).unwrap().places;
    assert_eq!(places, super::list_places(rom).unwrap());

    assert_eq!(
        places.pages.each_ref().map(|row| row.script),
        [
            PageScript::One,
            PageScript::Two,
            PageScript::Three,
            PageScript::Four,
            PageScript::Five,
            PageScript::Six
        ]
    );
    assert_eq!(
        places.pages.map(|row| row.start),
        [0x9300, 0x9310, 0x9320, 0x9330, 0x9340, 0x9350]
    );
    assert_eq!(
        places.eyes.each_ref().map(|row| row.script),
        [EyesScript::Blinking, EyesScript::Staring]
    );
    assert_eq!(places.eyes.map(|row| row.start), [0x9360, 0xd613]);
    assert_eq!(
        places.caret.each_ref().map(|row| row.script),
        [CaretScript::Steady, CaretScript::Blinking]
    );
    assert_eq!(places.caret.map(|row| row.start), [0x9380, 0xcc03]);
}

#[test]
fn each_baby_role_keeps_its_own_locations() {
    let mut image = scene();
    image.put(0x8b, 0xce6b, &[0x93a0]);
    image.put(0x8b, 0xce65, &[0x93b0]);
    image.put(0x8b, 0x93a0, &[23, 0x8d68, 0x94bc, 0x93a0]);
    image.put(0x8b, 0x93b0, &[29, 0x8d68, 0x94bc, 0x93b0]);
    let rom = Lorom::new(image.bytes());
    let places = super::import_with_places(rom).unwrap().places;
    assert_eq!(places, super::list_places(rom).unwrap());
    assert_eq!(places.baby.script(), BabyScript::Examination);
    assert_eq!(places.delivery.script(), BabyScript::Delivery);
    assert_eq!(places.baby.step_at(0x93a0), Some(At::Before(StepIndex(0))));
    assert_eq!(places.baby.step_at(0x93a4), Some(At::On(StepIndex(0))));
    assert_eq!(places.baby.step_at(0x93b0), None);
    assert_eq!(
        places.delivery.step_at(0x93b0),
        Some(At::Before(StepIndex(0)))
    );
    assert_eq!(places.delivery.step_at(0x93b4), Some(At::On(StepIndex(0))));
    assert_eq!(places.delivery.step_at(0x93a0), None);
}

#[test]
fn each_page_keeps_its_own_script() {
    let image = distinct_script_roles();
    let scene = import(Lorom::new(image.bytes())).unwrap().scene;
    for (role, hold) in [
        (PageScript::One, 11),
        (PageScript::Two, 27),
        (PageScript::Three, 43),
        (PageScript::Four, 59),
        (PageScript::Five, 75),
        (PageScript::Six, 91),
    ] {
        assert_eq!(
            scene.pages[role].step(StepIndex(0)),
            Some(&held_nothing(hold))
        );
    }
}

#[test]
fn each_eyes_and_caret_role_keeps_its_own_script() {
    let image = distinct_script_roles();
    let scene = import(Lorom::new(image.bytes())).unwrap().scene;
    let first = StepIndex(0);
    assert_eq!(
        scene.eyes[EyesScript::Blinking].step(first),
        Some(&held_nothing(107))
    );
    assert_eq!(
        scene.eyes[EyesScript::Staring].step(first),
        Some(&held_nothing(18))
    );
    assert_eq!(
        scene.caret[CaretScript::Steady].step(first),
        Some(&held_nothing(19))
    );
    assert_eq!(
        scene.caret[CaretScript::Blinking].step(first),
        Some(&held_nothing(20))
    );
}

fn held_nothing(hold: u16) -> Step<scenes::intro::state::IntroPictures> {
    Step::Show {
        shows: Shows::Nothing,
        hold: Frames::new(hold).unwrap(),
    }
}
