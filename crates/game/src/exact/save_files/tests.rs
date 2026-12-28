use super::{BatteryImage, BootProgress, EncodedRun, Format, SaveFormat, explored_cells};
use types::Area;

#[test]
fn opaque_payload_and_battery_round_trip() {
    let format = Format::test_format();
    let image = BatteryImage::new(
        (0..::save_files::IMAGE_BYTES)
            .map(|i| (i.wrapping_mul(7) ^ (i >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    assert_eq!(format.image(&format.cartridge(&image)), image);
    let payload = EncodedRun::new(
        (0..u16::try_from(::save_files::PAYLOAD_WORDS).unwrap())
            .map(|word| word.wrapping_mul(9187).wrapping_add(39))
            .collect(),
    )
    .unwrap();
    assert_eq!(format.encode(&format.decode(&payload)), payload);
}

struct Mark {
    area: Area,
    byte: usize,
    value: u8,
}

impl Mark {
    const fn new(area: Area, byte: usize, value: u8) -> Self {
        Self { area, byte, value }
    }
}

fn marked(
    cells: &types::save_files::ExploredCells,
    area: Area,
    marks: &[Mark],
) -> types::save_files::ExploredCells {
    types::save_files::ExploredCells::new(
        cells
            .as_slice()
            .iter()
            .enumerate()
            .map(|(byte, &old)| marked_byte(marks, area, byte).unwrap_or(old))
            .collect(),
    )
    .expect("a marked map keeps its length")
}

fn marked_byte(marks: &[Mark], area: Area, byte: usize) -> Option<u8> {
    marks
        .iter()
        .rfind(|mark| mark.area == area && mark.byte == byte)
        .map(|mark| mark.value)
}

#[test]
fn packed_maps_project_selected_cells_in_order_without_ceres() {
    let format = Format::test_format();
    let marks = [
        Mark::new(Area::Crateria, 47, 0x11),
        Mark::new(Area::Crateria, 12, 0x22),
        Mark::new(Area::Crateria, 13, 0x33),
        Mark::new(Area::Brinstar, 33, 0x44),
        Mark::new(Area::Ceres, 47, 0x55),
    ];
    let blank = format.decode(&EncodedRun::zeroed());
    let run = ::save_files::RunSnapshot {
        maps: blank.maps.map(|area, cells| marked(&cells, area, &marks)),
        ..blank
    };
    let payload = format.encode(&run);
    assert_eq!(payload.as_slice()[174..176], [0x2211, 0x4411]);
    let decoded = format.decode(&payload);
    assert_eq!(decoded.maps[Area::Crateria].as_slice()[47], 0x11);
    assert_eq!(decoded.maps[Area::Crateria].as_slice()[13], 0);
    assert_eq!(decoded.maps[Area::Ceres].as_slice()[47], 0);
}

#[test]
fn recognized_and_opaque_supply_words_round_trip() {
    use ::save_files::Stored;
    use types::save_files::OpaqueValue;
    use types::supplies::{Ammo, ReserveMode, Selectable, Stock};

    let format = Format::test_format();
    let mut payload = EncodedRun::zeroed();
    for (weapon, selected) in [
        (0, Stored::Known(None)),
        (1, Stored::Known(Some(Selectable::Ammo(Ammo::Missiles)))),
        (
            2,
            Stored::Known(Some(Selectable::Ammo(Ammo::SuperMissiles))),
        ),
        (3, Stored::Known(Some(Selectable::Ammo(Ammo::PowerBombs)))),
        (4, Stored::Known(Some(Selectable::GrappleBeam))),
        (5, Stored::Known(Some(Selectable::XRayScope))),
        (u16::MAX, Stored::Unrecognized(OpaqueValue::Word(u16::MAX))),
    ] {
        for (mode, reserve_mode) in [
            (0, Stored::Known(ReserveMode::NoTank)),
            (1, Stored::Known(ReserveMode::Automatic)),
            (2, Stored::Known(ReserveMode::Manual)),
            (u16::MAX, Stored::Unrecognized(OpaqueValue::Word(u16::MAX))),
        ] {
            SupplyWords { mode, weapon }.install(&mut payload);
            let run = format.decode(&payload);
            assert_eq!(run.profile.weapon, selected);
            assert_eq!(run.profile.reserve_mode, reserve_mode);
            assert_eq!(
                run.profile.ammunition[Ammo::Missiles],
                Stock {
                    count: u16::MAX,
                    capacity: 10,
                }
            );
            assert_eq!(format.encode(&run), payload);
        }
    }
}

#[test]
fn destination_and_area_words_round_trip_even_when_unnamed() {
    use ::save_files::{Destination, StoredArea};
    use types::save_files::OpaqueValue;

    let format = Format::test_format();
    let mut payload = EncodedRun::zeroed();
    for (code, destination) in [
        (0, Destination::Intro),
        (5, Destination::InPlay),
        (0x1f, Destination::CeresArrival),
        (0x22, Destination::ZebesFlight),
        (6, Destination::Unrecognized(OpaqueValue::Word(6))),
    ] {
        for (stored, area) in [
            (0, StoredArea::Known(Area::Crateria)),
            (1, StoredArea::Known(Area::Brinstar)),
            (2, StoredArea::Known(Area::Norfair)),
            (3, StoredArea::Known(Area::WreckedShip)),
            (4, StoredArea::Known(Area::Maridia)),
            (5, StoredArea::Known(Area::Tourian)),
            (6, StoredArea::Known(Area::Ceres)),
            (7, StoredArea::Unrecognized(OpaqueValue::Word(7))),
        ] {
            RestartWords {
                destination: code,
                area: stored,
            }
            .install(&mut payload);
            let run = format.decode(&payload);
            assert_eq!(run.restart.destination, destination);
            assert_eq!(run.restart.area, area);
            assert_eq!(format.encode(&run), payload);
        }
    }
}

struct SupplyWords {
    mode: u16,
    weapon: u16,
}

impl SupplyWords {
    fn install(self, payload: &mut EncodedRun) {
        payload
            .as_mut_slice()
            .get_mut(15..25)
            .unwrap()
            .copy_from_slice(&[self.mode, 0, 0, u16::MAX, 10, 0, 0, 0, 0, self.weapon]);
    }
}

struct RestartWords {
    destination: u16,
    area: u16,
}

impl RestartWords {
    fn install(self, payload: &mut EncodedRun) {
        payload
            .as_mut_slice()
            .get_mut(170..173)
            .unwrap()
            .copy_from_slice(&[self.destination, 0, self.area]);
    }
}

#[test]
fn boot_testing_patterns_only_the_remaining_words() {
    let initial =
        BatteryImage::new(std::iter::repeat_n(0x55, ::save_files::IMAGE_BYTES).collect()).unwrap();
    let full: Vec<u8> = (0_u16..4096).rev().flat_map(u16::to_le_bytes).collect();
    assert_eq!(
        BootProgress::Testing(0).image(initial.clone()).as_slice(),
        full
    );

    let partial: Vec<u8> = std::iter::repeat_n(0, 8188).chain([1, 0, 0, 0]).collect();
    assert_eq!(
        BootProgress::Testing(4094)
            .image(initial.clone())
            .as_slice(),
        partial
    );
    let expected = BatteryImage::zeroed();
    assert_eq!(BootProgress::Testing(4095).image(initial.clone()), expected);
    assert_eq!(BootProgress::Testing(4096).image(initial.clone()), expected);
    assert_eq!(BootProgress::Testing(4097).image(initial.clone()), initial);
}

#[test]
fn boot_restoring_patterns_only_the_prefix() {
    let initial =
        BatteryImage::new(std::iter::repeat_n(0x55, ::save_files::IMAGE_BYTES).collect()).unwrap();
    let full: Vec<u8> = (0_u16..4096).rev().flat_map(u16::to_le_bytes).collect();
    assert_eq!(
        BootProgress::Restoring(4096)
            .image(initial.clone())
            .as_slice(),
        full
    );

    let partial = BatteryImage::new(
        [0xff, 0x0f]
            .into_iter()
            .chain(std::iter::repeat_n(0x55, 8190))
            .collect(),
    )
    .unwrap();
    assert_eq!(BootProgress::Restoring(1).image(initial.clone()), partial);
    assert_eq!(BootProgress::Restoring(0).image(initial.clone()), initial);
    assert_eq!(
        BootProgress::Restoring(4097).image(initial.clone()),
        initial
    );
}

const fn explored_byte(byte: usize) -> u8 {
    match byte {
        0 => 0x80,
        131 => 0x01,
        124 => 0x40,
        255 => 0x02,
        _ => 0,
    }
}

#[test]
fn explored_map_keeps_bits_and_pages_in_cartridge_order() {
    use types::Pair;

    let mut marked = hud::MapCellSet::default();
    for (x, y) in [(0, 0), (63, 0), (1, 31), (62, 31)] {
        marked.insert(Pair { x, y });
    }
    let bitmap = explored_cells(&marked).to_bitmap();
    let expected = core::array::from_fn(explored_byte);
    assert_eq!(bitmap, expected);
    assert_eq!(
        crate::content::map_cells(&data::map::MapCells::from_bitmap(&bitmap)),
        marked
    );
    marked.insert(Pair { x: 0, y: 1 });
    assert_eq!(explored_cells(&marked).to_bitmap().get(4), Some(&0x80));
}
