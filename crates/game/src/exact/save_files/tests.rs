use super::{BatteryImage, BootProgress, EncodedRun, Format, explored_cells};
use ::save_files::RunSnapshot;
use enum_map::EnumMap;
use types::Area;
use types::save_files::ExploredCells;

#[test]
fn opaque_payload_and_battery_round_trip() {
    let format = Format::test_format();
    let image = BatteryImage::new(
        (0..super::IMAGE_BYTES)
            .map(|i| (i.wrapping_mul(7) ^ (i >> 4)).to_le_bytes()[0])
            .collect(),
    )
    .unwrap();
    assert_eq!(format.image(&format.cartridge(&image)), image);
    let payload = EncodedRun::new(
        (0..u16::try_from(super::PAYLOAD_WORDS).unwrap())
            .map(|word| word.wrapping_mul(9187).wrapping_add(39))
            .collect(),
    )
    .unwrap();
    assert_eq!(format.encode(&format.decode(&payload)), Ok(payload));
}

fn marked_cell(area: Area, cell: usize) -> u8 {
    match area {
        Area::Crateria => match cell {
            47 => 0x11,
            12 => 0x22,
            13 => 0x33,
            _ => 0,
        },
        Area::Brinstar => match cell {
            33 => 0x44,
            _ => 0,
        },
        Area::Ceres => match cell {
            47 => 0x55,
            _ => 0,
        },
        Area::Maridia | Area::Norfair | Area::Tourian | Area::WreckedShip => 0,
    }
}

fn marked_cells(area: Area) -> ExploredCells {
    ExploredCells::new(
        (0..ExploredCells::zeroed().as_slice().len())
            .map(|cell| marked_cell(area, cell))
            .collect(),
    )
    .expect("explored cells hold one byte per cell")
}

#[test]
fn packed_maps_project_selected_cells_in_order_without_ceres() {
    let format = Format::test_format();
    let RunSnapshot {
        profile,
        progress,
        restart,
        tail,
        history,
        ..
    } = format.decode(&EncodedRun::zeroed());
    let run = RunSnapshot {
        profile,
        progress,
        maps: EnumMap::from_fn(marked_cells),
        restart,
        tail,
        history,
    };
    let payload = format.encode(&run).unwrap();
    assert_eq!(
        payload.as_slice().get(174..176),
        Some([0x2211, 0x4411].as_slice())
    );
    let decoded = format.decode(&payload);
    assert_eq!(decoded.maps[Area::Crateria].as_slice().get(47), Some(&0x11));
    assert_eq!(decoded.maps[Area::Crateria].as_slice().get(13), Some(&0));
    assert_eq!(decoded.maps[Area::Ceres].as_slice().get(47), Some(&0));
}

const EXPECTED_MISSILES: types::supplies::Stock = types::supplies::Stock {
    count: u16::MAX,
    capacity: 10,
};

#[test]
fn recognized_and_opaque_supply_words_round_trip() {
    use ::save_files::Stored;
    use types::save_files::OpaqueValue;
    use types::supplies::{Ammo, ReserveMode, Selectable};

    let format = Format::test_format();
    let mut payload = EncodedRun::zeroed();

    for (weapon, selected) in [
        (0, None),
        (1, Some(Stored::Known(Selectable::Ammo(Ammo::Missiles)))),
        (
            2,
            Some(Stored::Known(Selectable::Ammo(Ammo::SuperMissiles))),
        ),
        (3, Some(Stored::Known(Selectable::Ammo(Ammo::PowerBombs)))),
        (4, Some(Stored::Known(Selectable::GrappleBeam))),
        (5, Some(Stored::Known(Selectable::XRayScope))),
        (
            u16::MAX,
            Some(Stored::Unrecognized(OpaqueValue::Word(u16::MAX))),
        ),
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
            assert_eq!(run.profile.ammunition[Ammo::Missiles], EXPECTED_MISSILES);
            assert_eq!(format.encode(&run).unwrap(), payload);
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
            assert_eq!(format.encode(&run).unwrap(), payload);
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
        BatteryImage::new(std::iter::repeat_n(0x55, super::IMAGE_BYTES).collect()).unwrap();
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
        BatteryImage::new(std::iter::repeat_n(0x55, super::IMAGE_BYTES).collect()).unwrap();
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

fn explored_byte(byte: usize) -> u8 {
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
    marked.extend([
        Pair { x: 0, y: 0 },
        Pair { x: 63, y: 0 },
        Pair { x: 1, y: 31 },
        Pair { x: 62, y: 31 },
    ]);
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

fn raw_start_words() -> EncodedRun {
    let mut payload = EncodedRun::zeroed();
    for offset in [4, 8] {
        payload
            .as_mut_slice()
            .get_mut(offset..=offset)
            .unwrap()
            .fill(0x1000);
    }
    payload
}

#[test]
fn typed_start_is_refused_while_its_opaque_word_is_preserved() {
    use ::save_files::{MoveDirection, PlayerProfile};
    use types::ControllerButton;
    use types::save_files::{Binding, Control, OpaqueValue};

    let format = Format::test_format();
    let payload = raw_start_words();
    let run = format.decode(&payload);
    let raw = Binding::Unrecognized(OpaqueValue::Word(0x1000));
    assert_eq!(run.profile.controls[Control::Shoot], raw);
    assert_eq!(run.profile.directions[MoveDirection::Up], raw);
    assert_eq!(format.encode(&run).unwrap(), payload);
    let start = Binding::Button(ControllerButton::Start);
    let mut controls = run.profile.controls;
    controls[Control::Shoot] = start;
    let mut directions = run.profile.directions;
    directions[MoveDirection::Up] = start;
    for profile in [
        PlayerProfile {
            controls,
            ..run.profile.clone()
        },
        PlayerProfile {
            directions,
            ..run.profile.clone()
        },
    ] {
        let invalid = RunSnapshot {
            profile,
            ..run.clone()
        };
        assert_eq!(format.encode(&invalid), Err(ControllerButton::Start));
    }
}

#[test]
fn saved_runs_match_the_cartridge_after_map_and_profile_edits() {
    use save_files::{CheckValue, StorageRules};
    let format = Format::test_format();
    let rules = format.rules();
    let cleared = rules.cleared();
    assert_eq!(cleared.run, format.decode(&EncodedRun::zeroed()));
    assert_eq!(cleared.check, CheckValue(0));
    let payload = EncodedRun::new(
        (0..u16::try_from(super::PAYLOAD_WORDS).unwrap())
            .map(|word| word.wrapping_mul(137).wrapping_add(0xf125))
            .collect(),
    )
    .unwrap();
    let original = format.decode(&payload);
    let edited = RunSnapshot {
        maps: EnumMap::from_fn(marked_cells),
        profile: save_files::PlayerProfile {
            play_time: save_files::NO_PLAY_TIME,
            settings: types::options::Settings::default(),
            ..original.profile.clone()
        },
        ..original.clone()
    };
    for run in [original, edited] {
        let expected = format.encode(&run).unwrap();
        let stored = rules.project(&run).unwrap();
        assert_eq!(
            stored.check,
            CheckValue(super::integrity_pair(&expected).sum)
        );
        assert_eq!(stored.run, format.decode(&expected));
        assert_eq!(rules.project(&stored.run).unwrap(), stored);
    }
}
