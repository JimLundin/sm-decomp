use super::{
    Behaviour, KnownSpecies, Lorom, MappedSpecies, Placement, RomAddress, Routine, Routines,
    Species, SpeciesAi, SpeciesBody, SpeciesGraphics, SpeciesId, SpeciesKey, SpeciesMap,
    SpeciesTable, SpeciesTiles, population, species,
};
use crate::rom::{TestPatch, blank_image};

const fn known(key: SpeciesKey, behaviour: Behaviour) -> KnownSpecies {
    KnownSpecies { key, behaviour }
}

const fn mapped(key: SpeciesKey, id: u16, behaviour: Behaviour) -> MappedSpecies {
    MappedSpecies {
        key,
        id: SpeciesId(id),
        behaviour,
    }
}

fn file(bank: u8, offset: u16) -> usize {
    (usize::from(bank & 0x7f) << 15) | usize::from(offset & 0x7fff)
}

fn put(bank: u8, offset: u16, bytes: &[u8]) -> TestPatch {
    TestPatch::bytes(file(bank, offset), bytes)
}

const TERMINATED_PLACEMENTS: [Placement; 2] = [
    Placement {
        species: SpeciesKey::MORPH_BALL_EYE,
        x: 1,
        y: 2,
        init: 3,
        properties: 4,
        extra_properties: 5,
        parameter_1: 6,
        parameter_2: 7,
    },
    Placement {
        species: SpeciesKey::ELEVATOR,
        x: 8,
        y: 9,
        init: 10,
        properties: 11,
        extra_properties: 12,
        parameter_1: 13,
        parameter_2: 14,
    },
];

#[test]
fn a_population_decodes_to_its_terminator_and_quota() {
    let image = blank_image(
        0x11_0000,
        &[
            TestPatch::words(
                RomAddress::new(0xa1, 0x9000),
                &[
                    0xe6bf, 1, 2, 3, 4, 5, 6, 7, 0xd73f, 8, 9, 10, 11, 12, 13, 14, 0xffff,
                ],
            ),
            put(0xa1, 0x9022, &[3]),
        ],
    );
    let decoded = population(Lorom::new(&image), RomAddress::new(0xa1, 0x9000)).unwrap();
    assert_eq!(decoded.kill_quota, 3);
    assert_eq!(decoded.placements.len(), 2);
    let placements = decoded.placements.as_array::<2>().unwrap();
    assert_eq!(
        placements
            .iter()
            .zip(TERMINATED_PLACEMENTS.iter())
            .position(|(actual, expected)| actual != expected),
        None,
        "placements differ from the authored population order"
    );
}

const fn header_routine(offset: u16) -> Routine {
    Routine(RomAddress::new(0xa8, offset))
}

const HEADER_ROUTINES: Routines = Routines {
    init: header_routine(0x8012),
    main: header_routine(0x8018),
    grapple: header_routine(0x801a),
    hurt: header_routine(0x801c),
    frozen: header_routine(0x801e),
    time_frozen: header_routine(0x8020),
    power_bomb: header_routine(0x8028),
    touch: header_routine(0x8030),
    shot: header_routine(0x8032),
};

const HEADER_SPECIES: Species = Species {
    key: SpeciesKey::MORPH_BALL_EYE,
    body: SpeciesBody {
        health: 0x8004,
        damage: 0x8006,
        radius_x: 0x8008,
        radius_y: 0x800a,
        parts: 0x8014,
    },
    graphics: SpeciesGraphics {
        tile_bytes: 0x8000,
        palette: RomAddress::new(0xa8, 0x8002),
        tiles: SpeciesTiles {
            address: RomAddress::new(0x9a, 0xb100),
            layer: 0x02,
        },
        hurt_flash: 0x05,
        death_animation: 0x8022,
    },
    ai: SpeciesAi {
        bank: 0xa8,
        routines: HEADER_ROUTINES,
    },
    cry: 0x800e,
    boss: 0x8010,
    drops: 0x803a,
    vulnerabilities: 0x803c,
    name: 0x803e,
};

#[test]
fn a_species_header_decodes_each_field_at_its_offset() {
    let header: Vec<u16> = (0..32_u16)
        .map(|index| 0x8000 | index.wrapping_mul(2))
        .collect();
    let image = blank_image(
        0x11_0000,
        &[
            TestPatch::words(RomAddress::new(0xa0, 0xe6bf), &header),
            put(0xa0, 0xe6cb, &[0xa8, 0x05]),
            put(0xa0, 0xe6f5, &[0x00, 0xb1, 0x9a]),
            put(0xa0, 0xe6f8, &[0x02]),
        ],
    );
    assert_eq!(
        species(Lorom::new(&image), SpeciesKey::MORPH_BALL_EYE),
        Ok(HEADER_SPECIES)
    );
}

#[test]
fn the_species_map_gives_dense_ids_in_load_order() {
    let map = SpeciesMap::slice_zero();
    assert_eq!(
        map.get(SpeciesKey::ELEVATOR),
        Some(mapped(SpeciesKey::ELEVATOR, 1, Behaviour::Elevator))
    );
    assert_eq!(map.get(SpeciesKey(0x1234)), None);
    let repeated = Vec::from([
        known(SpeciesKey::ELEVATOR, Behaviour::Elevator),
        known(SpeciesKey::ELEVATOR, Behaviour::Elevator),
    ]);
    assert_eq!(SpeciesMap::new(repeated), None);
}

fn check_room_species(rom: Lorom<'_>) {
    let table = SpeciesTable::load(rom, SpeciesMap::slice_zero()).unwrap();
    let eye = table.get(SpeciesId(0)).unwrap();
    assert_eq!(
        (eye.ai.bank, eye.body.parts, eye.body.health),
        (0xa8, 2, 0x14)
    );
    assert_eq!(
        (eye.graphics.tiles.address, eye.graphics.tiles.layer),
        (RomAddress::new(0xb1, 0x9a00), 5)
    );
    let elevator = table.get(SpeciesId(1)).unwrap();
    assert_eq!(
        (
            elevator.ai.bank,
            elevator.body.radius_x,
            elevator.body.radius_y
        ),
        (0xa3, 0x10, 0x08)
    );
    assert_eq!(elevator.graphics.tiles.layer, 5);
    let face = table.get(SpeciesId(2)).unwrap();
    assert_eq!(
        (face.ai.bank, face.graphics.palette),
        (0xa8, RomAddress::new(0xa8, 0xe7ac))
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_morph_ball_rooms_enemies_decode_as_the_bank_logs_say() {
    let cartridge = crate::rom::required_rom();
    let rom = cartridge.lorom();
    let decoded = population(rom, RomAddress::new(0xa1, 0x93ac)).unwrap();
    let species_order: Vec<SpeciesKey> = decoded
        .placements
        .iter()
        .map(|placement| placement.species)
        .collect();
    assert_eq!(
        species_order,
        [
            SpeciesKey::MORPH_BALL_EYE,
            SpeciesKey::MORPH_BALL_EYE,
            SpeciesKey::ELEVATOR,
            SpeciesKey::BRINSTAR_FACE_BLOCK,
            SpeciesKey::BRINSTAR_FACE_BLOCK,
            SpeciesKey::BRINSTAR_FACE_BLOCK,
            SpeciesKey::BRINSTAR_FACE_BLOCK,
        ]
    );
    assert_eq!(decoded.kill_quota, 0);
    assert_eq!(
        decoded
            .placements
            .get(2)
            .map(|placement| (placement.x, placement.y)),
        Some((0x0580, 0x02c2))
    );
    assert_eq!(
        decoded
            .placements
            .first()
            .map(|placement| placement.parameter_2),
        Some(0x8000)
    );

    check_room_species(rom);
}

#[test]
fn species_ordinals_are_key_identity_in_input_order() {
    let first = SpeciesKey(21);
    let second = SpeciesKey(37);
    let reversed = SpeciesMap::new(Vec::from([
        known(second, Behaviour::FaceBlock),
        known(first, Behaviour::FaceBlock),
    ]))
    .unwrap();
    assert_eq!(
        reversed.get(second),
        Some(mapped(second, 0, Behaviour::FaceBlock))
    );
    assert_eq!(
        reversed.get(first),
        Some(mapped(first, 1, Behaviour::FaceBlock))
    );
    assert_eq!(
        reversed.iter().last(),
        Some(mapped(first, 1, Behaviour::FaceBlock))
    );
    let duplicate = Vec::from([
        known(first, Behaviour::FaceBlock),
        known(first, Behaviour::Elevator),
    ]);
    assert_eq!(SpeciesMap::new(duplicate), None);
    assert_eq!(SpeciesMap::new(Vec::new()).unwrap().iter().next(), None);
}

#[test]
fn species_ordinal_capacity_excludes_maximum_id() {
    let capacity = u16::MAX;
    let last = capacity.saturating_sub(1);
    let rows = (0..capacity)
        .rev()
        .map(|key| known(SpeciesKey(key), Behaviour::Elevator));
    let largest = SpeciesMap::new(rows.clone().collect()).unwrap();
    assert_eq!(
        largest.get(SpeciesKey(last)),
        Some(mapped(SpeciesKey(last), 0, Behaviour::Elevator))
    );
    assert_eq!(
        largest.get(SpeciesKey(0)),
        Some(mapped(SpeciesKey(0), last, Behaviour::Elevator))
    );
    assert_eq!(largest.iter().count(), usize::from(capacity));

    let oversized = rows.chain([known(SpeciesKey(capacity), Behaviour::Elevator)]);
    assert_eq!(SpeciesMap::new(oversized.collect()), None);
}
