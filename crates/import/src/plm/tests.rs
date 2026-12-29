use super::{
    Extension, ItemPlm, PlmKind, PlmPopulation, RomAddress, ScrollArea, ScrollChange,
    ScrollChangesId, population,
};
use crate::rom::{Lorom, TestPatch, blank_image};

fn room_bank(offset: u16) -> usize {
    usize::from(offset & 0x7fff) | 0x78000
}

fn list(at: u16, bytes: &[u8]) -> TestPatch {
    TestPatch::bytes(room_bank(at), bytes)
}

fn image(population: &[u8], lists: Vec<TestPatch>) -> Vec<u8> {
    let patches: Vec<TestPatch> = std::iter::once(list(0x8000, population))
        .chain(lists)
        .collect();
    blank_image(0x80000, &patches)
}

const AT: RomAddress = RomAddress::new(0x8f, 0x8000);

fn shared_list_image() -> Vec<u8> {
    let population = [
        0x03, 0xb7, 31, 43, 0x00, 0x90, 0x47, 0xb6, 8, 35, 0x00, 0x80, 0x3b, 0xb6, 88, 33, 0x00,
        0x80, 0x03, 0xb7, 87, 10, 0x00, 0x90, 0x23, 0xef, 69, 41, 0x1a, 0x00, 0x00, 0x00,
    ];
    image(
        &population,
        Vec::from([list(0x9000, &[18, 2, 13, 0, 0x80])]),
    )
}

fn check_shared_changes(decoded: &super::DecodedPopulation, first: ScrollChangesId) {
    assert_eq!(decoded.plms.scroll_changes.len(), 1);
    assert_eq!(
        decoded.plms.changes(first),
        Some(
            [
                ScrollChange {
                    screen: 18,
                    area: ScrollArea::Green
                },
                ScrollChange {
                    screen: 13,
                    area: ScrollArea::Red
                },
            ]
            .as_slice()
        )
    );
}

#[test]
fn each_entry_decodes_to_its_kind_and_a_shared_list_once() {
    let rom = shared_list_image();
    let decoded = super::population(Lorom::new(&rom), AT).unwrap();
    let first = ScrollChangesId(0);
    assert_eq!(
        decoded.scroll_lists.id(RomAddress::new(0x8f, 0x9000)),
        Some(first)
    );
    assert_eq!(decoded.scroll_lists.id(RomAddress::new(0x8f, 0x8000)), None);
    let kinds: Vec<PlmKind> = decoded
        .plms
        .entries
        .iter()
        .map(|entry| entry.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            PlmKind::Scroll(first),
            PlmKind::Extension(Extension::Up),
            PlmKind::Extension(Extension::Right),
            PlmKind::Scroll(first),
            PlmKind::Item(ItemPlm::MorphBall, 0x1a),
        ]
    );
    assert_eq!(
        decoded.plms.entries.first().map(|entry| (entry.x, entry.y)),
        Some((31, 43))
    );
    check_shared_changes(&decoded, first);
    let ids: Vec<u16> = kinds.iter().map(|kind| kind.id()).collect();
    assert_eq!(ids, [0xb703, 0xb647, 0xb63b, 0xb703, 0xef23]);
}

fn population_at(image: &[u8]) -> PlmPopulation {
    population(Lorom::new(image), AT).unwrap().plms
}

#[test]
fn an_unmodelled_plm_keeps_its_id_and_argument_and_a_byte_no_area_has_is_kept() {
    let rom = image(&[0x48, 0xc8, 1, 2, 0x34, 0x12, 0, 0], Vec::new());
    let decoded = population_at(&rom);
    assert_eq!(
        decoded.entries.first().map(|entry| entry.kind),
        Some(PlmKind::Unmodelled {
            id: 0xc848,
            argument: 0x1234
        })
    );
    assert_eq!(
        decoded.entries.first().map(|entry| entry.kind.id()),
        Some(0xc848)
    );
    let alternate = image(
        &[0x03, 0xb7, 0, 0, 0x00, 0x90, 0, 0],
        Vec::from([list(0x9000, &[13, 3, 0x80])]),
    );
    let next_population = population_at(&alternate);
    assert_eq!(
        next_population.changes(ScrollChangesId(0)),
        Some(
            [ScrollChange {
                screen: 13,
                area: ScrollArea::Unknown(3)
            }]
            .as_slice()
        )
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_morph_ball_rooms_plms_decode_as_the_bank_log_says() {
    let cartridge = crate::rom::required_rom();
    let decoded = population(cartridge.lorom(), RomAddress::new(0x8f, 0x867e)).unwrap();
    assert_eq!(decoded.plms.entries.len(), 17);
    let count = |wanted: fn(PlmKind) -> bool| {
        decoded
            .plms
            .entries
            .iter()
            .filter(|entry| wanted(entry.kind))
            .count()
    };
    assert_eq!(count(|kind| matches!(kind, PlmKind::Scroll(_))), 5);
    assert_eq!(count(|kind| kind == PlmKind::Extension(Extension::Up)), 8);
    assert_eq!(
        count(|kind| kind == PlmKind::Extension(Extension::Right)),
        3
    );
    let last = decoded.plms.entries.last().unwrap();
    assert_eq!(last.kind, PlmKind::Item(ItemPlm::MorphBall, 0x1a));
    assert_eq!((last.x, last.y), (69, 41));
    let lists: Vec<ScrollList> = [0x9f05, 0x9f08, 0x9f0b, 0x9f0e]
        .into_iter()
        .filter_map(|at| scroll_list(&decoded, at))
        .collect();
    assert_eq!(decoded.plms.scroll_changes.len(), lists.len());
    let change = |at, screen, area| ScrollList {
        at,
        changes: Vec::from([ScrollChange { screen, area }]),
    };
    assert_eq!(
        lists,
        [
            change(0x9f05, 18, ScrollArea::Blue),
            change(0x9f08, 18, ScrollArea::Red),
            change(0x9f0b, 13, ScrollArea::Green),
            change(0x9f0e, 13, ScrollArea::Red),
        ]
    );
}

#[derive(Debug, PartialEq)]
struct ScrollList {
    at: u16,
    changes: Vec<ScrollChange>,
}

fn scroll_list(decoded: &super::DecodedPopulation, at: u16) -> Option<ScrollList> {
    let id = decoded.scroll_lists.id(RomAddress::new(0x8f, at))?;
    Some(ScrollList {
        at,
        changes: decoded.plms.changes(id)?.to_vec(),
    })
}
