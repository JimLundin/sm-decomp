use super::{
    ActorFamily, BEACON, BODY_SETS, CERES_DOOR, CERES_DOOR_PLACE, CERES_RIDLEY, CERES_RIDLEY_PLACE,
    CERES_STEAM_PLACE, Colour, DoorEnemyTiles, END_OF_SET, END_OF_STEPS, EYE_SETS, EYE_STEPS,
    EnemyGraphics, EnemySheets, EnemyTilePatch, EnemyTileSource, LOAD, Lorom, PLACES, Pair,
    PopulationEntry, ROW_COLOURS, Reader, Refused, RomAddress, SIDEHOPPER, Side, SpeciesKey,
    SpriteRow, TAIL_WORTH_LOAD, TAIL_WORTH_STORE, TileRef, VentMount, Why, Wrapping, beacon,
    ceres_door_kind, ceres_ridley_colours, ceres_tail_worth, door_enemy_tiles, drawing_depths,
    graphics_set, import, room_population, starting_enemy_tiles, world,
};
use crate::rom::{Rom, TestPatch, blank_image, patched_image, test_offset};
use data::assets::actors::{BodyShades, SPECIES};
use data::assets::art::Tile;

fn image(at: RomAddress, bytes: &[u8]) -> Vec<u8> {
    blank_image(0x20_0000, &[TestPatch::at(at, bytes)])
}

const SETS: u8 = 0xb4;

#[test]
fn every_registered_species_has_one_place_in_id_order() {
    let ids: Vec<data::id::SpeciesId> = PLACES.iter().map(|entry| entry.id).collect();
    let registered: Vec<data::id::SpeciesId> = SPECIES.ids().collect();
    assert_eq!(ids, registered);
    for (place, entry) in PLACES.iter().enumerate() {
        assert_eq!(
            PLACES
                .iter()
                .take(place)
                .position(|other| other.pointer == entry.pointer),
            None
        );
    }
}

#[test]
fn a_graphics_set_names_each_species_with_the_low_byte_of_its_palette_word_as_its_row() {
    let at = RomAddress::new(SETS, 0x9000);
    let set = [0x3f, 0xe2, 0x02, 0xd0, 0x3f, 0xe1, 0x01, 0x00, 0xff, 0xff];
    let image = image(at, &set);
    let row = |row| SpriteRow::new(row).unwrap();
    assert_eq!(
        graphics_set(Lorom::new(&image), at),
        Ok(Vec::from([
            EnemyGraphics {
                species: CERES_DOOR,
                row: row(2),
            },
            EnemyGraphics {
                species: CERES_RIDLEY,
                row: row(1),
            },
        ]))
    );
}

#[test]
fn a_graphics_set_with_an_unknown_species_or_a_row_past_the_eight_is_refused() {
    let at = RomAddress::new(SETS, 0x9000);
    let unknown = image(at, &[0x34, 0x12, 0x00, 0x00, 0xff, 0xff]);
    assert_eq!(
        graphics_set(Lorom::new(&unknown), at),
        Err(Refused::new("enemy graphics set", Why::Unknown))
    );
    let past = image(at, &[0x3f, 0xe2, 0x08, 0x00, 0xff, 0xff]);
    assert_eq!(
        graphics_set(Lorom::new(&past), at),
        Err(Refused::new("enemy graphics set", Why::Range))
    );
}

#[test]
fn a_palette_row_is_sixteen_little_endian_words() {
    use data::assets::art::RowColours;
    let words: [u16; ROW_COLOURS] = [0, 0x001f, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x7c00];
    let bytes = words.map(u16::to_le_bytes);
    let read = Reader::new(Lorom::new(bytes.as_flattened()), "test palette");
    let palette = read.palette(RomAddress::new(0x80, 0x8000)).unwrap();
    let RowColours([_, second, .., last]) = palette;
    assert_eq!(second, Colour::new(0x001f).unwrap());
    assert_eq!(last, Colour::new(0x7c00).unwrap());
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_registered_species_and_the_shared_palettes_import_from_the_rom() {
    let rom = crate::rom::required_rom();
    let actors = import(rom.lorom()).unwrap();
    let depths = drawing_depths(rom.lorom()).unwrap();
    assert_eq!(
        [depths.overlay.get(), depths.vent.get(), depths.ridley.get()],
        [2, 5, 5]
    );
    let elevator = actors.species(data::assets::actors::ELEVATOR).unwrap();
    assert_eq!(elevator.palette, None);
    assert_eq!(actors.ceres_ridley.eye_steps.len(), 64);
    assert_eq!(actors.ceres_ridley.body_sets.len(), 16);
    assert_eq!(actors.ceres_tail_worth, 15);
    for id in SPECIES.ids() {
        let name = SPECIES.name_of(id).unwrap();
        assert_eq!(
            actors.species(id).map(|species| species.id),
            Some(id),
            "{name}"
        );
    }
}

#[test]
fn a_ceres_door_actor_is_named_by_its_first_parameter_and_no_other_value_imports() {
    let named = Vec::from_iter((0..=7).map(ceres_door_kind));
    assert_eq!(
        named,
        [
            Some(ActorFamily::Door(Side::Right)),
            Some(ActorFamily::Door(Side::Left)),
            Some(ActorFamily::ShaftOverlay),
            Some(ActorFamily::RidleyDoor),
            Some(ActorFamily::ShaftDoor),
            Some(ActorFamily::GetawayWall(Side::Left)),
            Some(ActorFamily::GetawayWall(Side::Right)),
            None,
        ]
    );
    assert_eq!(ceres_door_kind(0xffff), None);
}

#[test]
fn the_beacon_takes_the_first_six_colours_of_each_sixteen_byte_row() {
    let words = (0..8u16).flat_map(|row| (0..8u16).map(move |colour| row * 0x100 + colour));
    let bytes: Vec<u8> = words.flat_map(u16::to_le_bytes).collect();
    assert_eq!(bytes.len(), 8 * 16);
    let image = image(BEACON, &bytes);
    let sets = beacon(Lorom::new(&image)).unwrap().sets;
    for (row, set) in (0..).zip(sets) {
        let expected: Vec<data::assets::art::Colour> = (0..6)
            .map(|colour| Colour::new(row * 0x100 + colour).unwrap())
            .collect();
        assert_eq!(set.to_vec(), expected, "row {row}");
    }
}

fn body_shades(start: u16) -> BodyShades {
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
        .map(|offset| Colour::new(start.saturating_add(offset)).unwrap())
}

#[test]
fn ridleys_eye_steps_hold_the_sets_they_name_and_his_body_its_sixteen_sets() {
    let sets = |colours: u16| -> Vec<u8> {
        (0..16u16)
            .flat_map(|set| (0..colours).map(move |colour| set * 0x100 + colour))
            .flat_map(u16::to_le_bytes)
            .collect()
    };
    let image = blank_image(
        0x20_0000,
        &[
            TestPatch::at(EYE_STEPS, &[2, 0, 2, END_OF_STEPS]),
            TestPatch::at(EYE_SETS, &sets(3)),
            TestPatch::at(BODY_SETS, &sets(11)),
        ],
    );
    let set = |set: u16, colours: u16| -> Vec<Colour> {
        (0..colours)
            .map(|colour| Colour::new(set * 0x100 + colour).unwrap())
            .collect()
    };
    let ridley = ceres_ridley_colours(Lorom::new(&image)).unwrap();
    let steps = Vec::from_iter(ridley.eye_steps.iter().map(|step| step.to_vec()));
    assert_eq!(steps, [set(2, 3), set(0, 3), set(2, 3)]);
    assert_eq!(ridley.body_sets.len(), 16);
    let row_starts = [
        0x0000_u16, 0x0100, 0x0200, 0x0300, 0x0400, 0x0500, 0x0600, 0x0700, 0x0800, 0x0900, 0x0a00,
        0x0b00, 0x0c00, 0x0d00, 0x0e00, 0x0f00,
    ];
    let expected_body_sets = row_starts.map(body_shades);
    let body_sets = ridley.body_sets.as_array::<16>().unwrap();
    assert_eq!(
        body_sets
            .iter()
            .zip(expected_body_sets.iter())
            .position(|(actual, expected)| actual != expected),
        None,
        "body shade sets differ from the authored palette sequence"
    );

    for script in [[16, END_OF_STEPS], [END_OF_STEPS, 0]] {
        let scripted = patched_image(&image, &[TestPatch::at(EYE_STEPS, &script)]);
        assert_eq!(
            ceres_ridley_colours(Lorom::new(&scripted)),
            Err(Refused::new("Ceres Ridley eye steps", Why::Layout))
        );
    }
    let space = usize::from(EYE_SETS.offset - EYE_STEPS.offset);
    let unended: Vec<u8> = std::iter::repeat_n(1, space).collect();
    let after = test_offset(BODY_SETS) + 2 * 11 * 16;
    let filled = patched_image(
        &image,
        &[
            TestPatch::at(EYE_STEPS, &unended),
            TestPatch::bytes(after, &[END_OF_STEPS]),
        ],
    );
    assert_eq!(
        ceres_ridley_colours(Lorom::new(&filled)),
        Err(Refused::new("Ceres Ridley eye steps", Why::Layout))
    );
}

#[test]
fn ridleys_tail_worth_is_his_set_ups_load_and_other_code_there_is_refused() {
    let code: Vec<u8> = [LOAD, 0x34, 0x12]
        .into_iter()
        .chain(TAIL_WORTH_STORE)
        .collect();
    let rom = image(TAIL_WORTH_LOAD, &code);
    assert_eq!(ceres_tail_worth(Lorom::new(&rom)), Ok(0x1234));

    for at in 3..7 {
        let flipped = code.get(at).unwrap() ^ 1;
        let other = patched_image(&code, &[TestPatch::bytes(at, &[flipped])]);
        let changed_rom = image(TAIL_WORTH_LOAD, &other);
        assert_eq!(
            ceres_tail_worth(Lorom::new(&changed_rom)),
            Err(Refused::new("Ceres Ridley tail hit worth", Why::Unknown))
        );
    }
    let other = patched_image(&code, &[TestPatch::bytes(0, &[0xad])]);
    let alternate_rom = image(TAIL_WORTH_LOAD, &other);
    assert_eq!(
        ceres_tail_worth(Lorom::new(&alternate_rom)),
        Err(Refused::new("Ceres Ridley tail hit worth", Why::Unknown))
    );

    for (low, high, worth) in [
        (0xff, 0x7f, Ok(0x7fff)),
        (
            0x00,
            0x80,
            Err(Refused::new("Ceres Ridley tail hit worth", Why::Range)),
        ),
    ] {
        let replacement = patched_image(&code, &[TestPatch::bytes(1, &[low, high])]);
        let replaced_rom = image(TAIL_WORTH_LOAD, &replacement);
        assert_eq!(ceres_tail_worth(Lorom::new(&replaced_rom)), worth);
    }
}

fn population(entries: &[[u16; 8]]) -> Vec<u8> {
    let bytes: Vec<u8> = entries
        .iter()
        .flatten()
        .chain(&[0xffff])
        .flat_map(|word| word.to_le_bytes())
        .chain(core::iter::once(0))
        .collect();

    image(RomAddress::new(0xa1, 0x8000), &bytes)
}

const fn entry(species: SpeciesKey, x: u16, [first, second]: [u16; 2]) -> [u16; 8] {
    [species.address().offset, x, 0x48, 0, 0, 0, first, second]
}

#[test]
fn every_population_entry_keeps_its_slot_place_and_parameter() {
    let at = RomAddress::new(0xa1, 0x8000);
    let image = population(&[
        entry(CERES_DOOR_PLACE, 0x10, [3, 0]),
        entry(CERES_RIDLEY_PLACE, 0x20, [0, 0]),
        entry(SpeciesKey(0xd93f), 0x30, [7, 9]),
        entry(CERES_STEAM_PLACE, 0x40, [4, 0]),
    ]);
    let rom = Lorom::new(&image);
    let place = |x| Pair {
        x: Wrapping(x),
        y: Wrapping(0x48),
    };
    assert_eq!(
        room_population(rom, at).unwrap(),
        [
            PopulationEntry {
                family: ActorFamily::RidleyDoor,
                place: place(0x10)
            },
            PopulationEntry {
                family: ActorFamily::Ridley,
                place: place(0x20)
            },
            PopulationEntry {
                family: ActorFamily::Other {
                    species: world::Species(SIDEHOPPER.0),
                    parameters: [7, 9]
                },
                place: place(0x30),
            },
            PopulationEntry {
                family: ActorFamily::Vent(VentMount::ShaftLeft),
                place: place(0x40)
            },
        ]
    );
}

#[test]
fn a_room_can_omit_ridley_but_cannot_repeat_him_or_name_an_unregistered_species() {
    let at = RomAddress::new(0xa1, 0x8000);
    let none = population(&[entry(CERES_DOOR_PLACE, 0x10, [3, 0])]);
    let families: Vec<ActorFamily> = room_population(Lorom::new(&none), at)
        .unwrap()
        .iter()
        .map(|entry| entry.family)
        .collect();
    assert_eq!(families, [ActorFamily::RidleyDoor]);
    let twice = population(&[
        entry(CERES_RIDLEY_PLACE, 0x10, [0, 0]),
        entry(CERES_RIDLEY_PLACE, 0x20, [0, 0]),
    ]);
    assert_eq!(
        room_population(Lorom::new(&twice), at),
        Err(Refused::new("Ceres Ridley placements", Why::Layout))
    );
    for (species, parameter, record) in [
        (SpeciesKey(0x1234), 0, "population species"),
        (CERES_DOOR_PLACE, 7, "Ceres door kind"),
        (CERES_STEAM_PLACE, 6, "Ceres steam vent direction"),
    ] {
        let bad = population(&[entry(species, 0x10, [parameter, 0])]);
        assert_eq!(
            room_population(Lorom::new(&bad), at),
            Err(Refused::new(record, Why::Unknown))
        );
    }
}

#[test]
fn malformed_entries_are_reported_in_population_order() {
    let at = RomAddress::new(0xa1, 0x8000);
    let image = population(&[
        entry(CERES_STEAM_PLACE, 0x10, [6, 0]),
        entry(CERES_DOOR_PLACE, 0x20, [7, 0]),
    ]);
    assert_eq!(
        room_population(Lorom::new(&image), at),
        Err(Refused::new("Ceres steam vent direction", Why::Unknown))
    );
}

struct SpeciesSheet {
    header_at: RomAddress,
    transfer_word: u16,
    graphics: RomAddress,
}

impl SpeciesSheet {
    fn words(&self) -> [u16; 32] {
        [
            self.transfer_word,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            self.graphics.offset,
            u16::from(self.graphics.bank),
            0,
            0,
            0,
        ]
    }
}

const ENEMY_SHEETS: [SpeciesSheet; 2] = [
    SpeciesSheet {
        header_at: CERES_RIDLEY_PLACE.address(),
        transfer_word: 0x20,
        graphics: RomAddress::new(0x90, 0x9000),
    },
    SpeciesSheet {
        header_at: CERES_DOOR_PLACE.address(),
        transfer_word: 0x8020,
        graphics: RomAddress::new(0x90, 0x9100),
    },
];

fn sheet_header(sheet: &SpeciesSheet) -> TestPatch {
    TestPatch::words(sheet.header_at, &sheet.words())
}

fn enemy_tiles_with(changes: Vec<TestPatch>) -> Vec<u8> {
    let at = RomAddress::new(SETS, 0x9000);
    let patches: Vec<TestPatch> = std::iter::once(TestPatch::words(
        at,
        &[
            CERES_RIDLEY_PLACE.address().offset,
            1,
            CERES_DOOR_PLACE.address().offset,
            0x2002,
            END_OF_SET,
        ],
    ))
    .chain(ENEMY_SHEETS.iter().map(sheet_header))
    .chain([
        TestPatch::words(RomAddress::new(0x90, 0x9000), &[0x4888]),
        TestPatch::words(RomAddress::new(0x90, 0x9010), &[0x1424]),
    ])
    .chain(changes)
    .collect();
    blank_image(Rom::SIZE, &patches)
}

fn enemy_tile_fixture() -> Vec<u8> {
    enemy_tiles_with(Vec::new())
}

#[test]
fn both_enemy_paths_reference_the_same_imported_species_sheets() {
    let at = RomAddress::new(SETS, 0x9000);
    let image = enemy_tile_fixture();
    let mut sheets = EnemySheets::new();
    let arrival = starting_enemy_tiles(Lorom::new(&image), at, &mut sheets).unwrap();
    let door = door_enemy_tiles(Lorom::new(&image), at, &mut sheets).unwrap();
    assert_eq!(sheets.len(), 3);
    let ridley = EnemyTileSource::Species(CERES_RIDLEY);
    let doors = EnemyTileSource::Species(CERES_DOOR);
    assert_eq!(
        arrival,
        [
            EnemyTilePatch {
                first_sheet_tile: TileRef(0),
                source: EnemyTileSource::Common
            },
            EnemyTilePatch {
                first_sheet_tile: TileRef(64),
                source: ridley
            },
            EnemyTilePatch {
                first_sheet_tile: TileRef(32),
                source: doors
            },
        ]
    );
    assert_eq!(
        door,
        [
            DoorEnemyTiles {
                first_sprite_tile: TileRef(256),
                source: ridley
            },
            DoorEnemyTiles {
                first_sprite_tile: TileRef(32),
                source: doors
            },
        ]
    );
    let row = [1, 2, 4, 8, 3, 12, 0, 0];
    let first_row = |found: &EnemySheets| {
        found
            .get(&ridley)
            .and_then(|sheet| sheet.as_slice().first())
            .and_then(|Tile(rows)| rows.first())
            .copied()
    };
    assert_eq!(first_row(&sheets), Some(row));

    let changed = patched_image(
        &image,
        &[TestPatch::words(RomAddress::new(0x90, 0x9000), &[0x4808])],
    );
    let _ = door_enemy_tiles(Lorom::new(&changed), at, &mut sheets).unwrap();
    assert_eq!(first_row(&sheets), Some(row));

    let mut fresh = EnemySheets::new();
    let _ = door_enemy_tiles(Lorom::new(&changed), at, &mut fresh).unwrap();
    assert_eq!(first_row(&fresh), Some([0, 2, 4, 8, 3, 12, 0, 0]));
}

#[test]
fn both_enemy_paths_refuse_incomplete_tiles_in_set_order() {
    let at = RomAddress::new(SETS, 0x9000);
    let ridley = CERES_RIDLEY_PLACE.address();
    let door_header = CERES_DOOR_PLACE.address();
    let door_graphics = RomAddress::new(door_header.bank, door_header.offset + 54);
    let image = enemy_tiles_with(Vec::from([
        TestPatch::words(ridley, &[34]),
        TestPatch::words(door_graphics, &[0]),
    ]));
    let arrival =
        |bytes: &[u8]| starting_enemy_tiles(Lorom::new(bytes), at, &mut EnemySheets::new());
    let door = |bytes: &[u8]| door_enemy_tiles(Lorom::new(bytes), at, &mut EnemySheets::new());
    assert_eq!(
        arrival(&image),
        Err(Refused::new("starting enemy tile set", Why::Layout))
    );
    assert_eq!(
        door(&image),
        Err(Refused::new("door enemy tile set", Why::Layout))
    );

    let whole = patched_image(&image, &[TestPatch::words(ridley, &[32])]);
    assert_eq!(
        arrival(&whole),
        Err(Refused::new("starting enemy tile set", Why::Unknown))
    );
    assert_eq!(
        door(&whole),
        Err(Refused::new("door enemy tile set", Why::Unknown))
    );
}

#[test]
fn reordered_enemy_rows_keep_their_species_and_route_placement() {
    let set = RomAddress::new(SETS, 0x9000);
    let image = enemy_tiles_with(Vec::from([TestPatch::words(
        set,
        &[
            CERES_DOOR_PLACE.address().offset,
            0x3c80,
            CERES_RIDLEY_PLACE.address().offset,
            0x0120,
            END_OF_SET,
        ],
    )]));
    let rom = Lorom::new(&image);
    let mut sheets = EnemySheets::new();
    let arrivals = starting_enemy_tiles(rom, set, &mut sheets).unwrap();
    let doors = door_enemy_tiles(rom, set, &mut sheets).unwrap();
    let ridley = EnemyTileSource::Species(CERES_RIDLEY);
    let door = EnemyTileSource::Species(CERES_DOOR);
    assert_eq!(
        arrivals,
        [
            data::assets::actors::EnemyTilePatch {
                first_sheet_tile: TileRef(0),
                source: EnemyTileSource::Common
            },
            data::assets::actors::EnemyTilePatch {
                first_sheet_tile: TileRef(48),
                source: door
            },
            data::assets::actors::EnemyTilePatch {
                first_sheet_tile: TileRef(1089),
                source: ridley
            },
        ],
    );
    assert_eq!(
        doors,
        [
            data::assets::actors::DoorEnemyTiles {
                first_sprite_tile: TileRef(48),
                source: door
            },
            data::assets::actors::DoorEnemyTiles {
                first_sprite_tile: TileRef(256),
                source: ridley
            },
        ],
    );
    assert_ne!(sheets.get(&door), None);
    assert_ne!(sheets.get(&ridley), None);
}

#[test]
fn an_empty_enemy_set_only_admits_common_arrival_art() {
    let set = RomAddress::new(SETS, 0x9000);
    let image = enemy_tiles_with(Vec::from([TestPatch::words(set, &[END_OF_SET])]));
    let rom = Lorom::new(&image);
    let mut sheets = EnemySheets::new();
    assert_eq!(
        door_enemy_tiles(rom, set, &mut sheets).unwrap(),
        Vec::<DoorEnemyTiles>::new()
    );
    assert_eq!(sheets.keys().next(), None);
    assert_eq!(
        starting_enemy_tiles(rom, set, &mut sheets).unwrap(),
        [data::assets::actors::EnemyTilePatch {
            first_sheet_tile: TileRef(0),
            source: EnemyTileSource::Common
        }],
    );
    assert_eq!(sheets.len(), 1);
}
