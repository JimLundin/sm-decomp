use data::plm::{PlmEntry, PlmKind};
use data::room::RoomKey;
use import::rom::{Lorom, Rom, RomAddress};
use import::room::decode;
use session::progress::Supply;
use session::progress::{LocationId, Pickup};
use std::collections::{BTreeMap, BTreeSet};
use types::supplies::Ammo;
use types::{Beam, Item};

fn player_rom() -> Rom {
    let path = std::env::var_os("SM_ROM").expect("SM_ROM required for content checks");
    let image = std::fs::read(path).expect("player ROM readable");
    Rom::new(image).expect("player ROM identity")
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_pinned_cartridge_supplies_the_required_content() {
    assert_eq!(import::content(&player_rom()).err(), None);
}

#[test]
#[ignore = "requires the player's ROM"]
fn standard_background_round_trips_the_rom_sheet() {
    let rom = player_rom();
    let image = rom.lorom();
    let graphics = import::landing_site::import(image).unwrap();
    let encoded = game::exact::art::planar_2bpp(&graphics.background.0).unwrap();
    let expected = image.read(RomAddress::new(0x9a, 0xb200), 0x2000).unwrap();
    assert!(
        encoded
            .into_iter()
            .flat_map(u16::to_le_bytes)
            .eq(expected.iter().copied()),
        "standard BG3 ROM bytes"
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn standard_objects_round_trip_the_rom_sheet() {
    use game::production::played::room_video::RoomVideo;

    let rom = player_rom();
    let image = rom.lorom();
    let graphics = import::landing_site::import(image).unwrap();
    let expected = image.read(RomAddress::new(0x9a, 0xd200), 0x2e00).unwrap();
    let mut video = RoomVideo::default();
    video.standard_graphics(&graphics, 0).unwrap();
    video
        .finish_standard_objects(&graphics.sprites, &[])
        .unwrap();
    let words = video
        .video
        .memory
        .vram
        .get(0x6000..0x6000_usize.saturating_add(expected.len() / 2))
        .unwrap();
    assert_eq!(words.len().saturating_mul(2), expected.len());
    let difference = words
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .zip(expected)
        .position(|(actual, &expected)| actual != expected);
    assert_eq!(difference, None, "standard object ROM byte offset");
}

#[test]
#[ignore = "requires the player's ROM"]
fn samus_strips_encode_the_independent_cartridge_spans() {
    use data::assets::samus::TileStrip;
    use game::exact::art::planar_4bpp;
    use import::samus::rom_tables::records::tiles::TileDefinitionId;

    let image = player_rom();
    let rom = image.lorom();
    let (assets, places) = import::content(&image).unwrap();
    let tables = import::samus::read_tables(rom).unwrap();
    let compare = |strip: &TileStrip, source, count, family, id| {
        let expected = rom.read(source, count).unwrap();
        assert!(
            planar_4bpp(strip.tiles()) == expected,
            "Samus {family} strip {id} differs"
        );
    };
    let uploads = &assets.samus_body.uploads;
    assert_eq!(uploads.len(), tables.tiles.definition_count());
    for (index, upload) in uploads.iter().enumerate() {
        let id = TileDefinitionId(u16::try_from(index).unwrap());
        let pointer = tables.tiles.pointer(id).unwrap();
        let &[lo, hi, bank, first_lo, first_hi, second_lo, second_hi] = rom
            .read(RomAddress::new(0x92, pointer), 7)
            .unwrap()
            .first_chunk::<7>()
            .unwrap();
        let offset = u16::from_le_bytes([lo, hi]);
        let first = u16::from_le_bytes([first_lo, first_hi]);
        let second = u16::from_le_bytes([second_lo, second_hi]);
        let first_count = if first == 0 {
            0x1_0000
        } else {
            usize::from(first)
        };
        let source = RomAddress::new(bank, offset);
        assert_eq!(places.samus_sources[index], source.into());
        compare(&upload.first, source, first_count, "ordinary first", id.0);
        assert_eq!(upload.second.is_some(), second != 0);
        if let Some(strip) = &upload.second {
            let source = RomAddress::new(bank, offset.wrapping_add(first));
            compare(strip, source, usize::from(second), "ordinary second", id.0);
        }
    }
    let uploads = &assets.standing_samus.uploads;
    assert_eq!(uploads.len(), places.samus_standing_sources.len());
    for (&id, strip) in uploads {
        let source = places.samus_standing_sources.get(&id).unwrap();
        compare(
            strip,
            RomAddress::new(source.from.bank, source.from.offset),
            usize::from(source.words).wrapping_mul(2),
            "standing",
            id.0,
        );
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_selectable_pose_has_a_unique_valid_clip() {
    use player::appearance::Control;
    use types::program::Step;
    let rom = player_rom();
    let (assets, places) = import::content(&rom).unwrap();
    let clips = places.samus_clips;
    let poses = clips.poses();
    assert_eq!(poses.len(), data::assets::samus::map::MAP.len());
    for (at, imported) in poses.iter().enumerate() {
        assert!(
            poses
                .iter()
                .skip(at.saturating_add(1))
                .all(|other| other.figure != imported.figure)
        );
        let clip = assets.samus_body.clips.get(imported.figure).unwrap();
        let shown = |step| clip.hold(step).is_some();
        for (index, row) in (0..=u8::MAX).zip(&clip.program().0) {
            let frame = clip.frame(player::appearance::Step(index)).unwrap();
            let uploads = &assets.samus_body.uploads;
            let ids = frame
                .tiles
                .into_iter()
                .flat_map(|t| [Some(t.top), t.bottom]);
            assert!(ids.flatten().all(|id| usize::from(id.0) < uploads.len()));
            assert!(match *row {
                Step::Family(Control::Again(to)) => shown(to),
                Step::Family(Control::Branch(branch)) =>
                    shown(branch.spin) && shown(branch.space_jump) && shown(branch.screw_attack),
                Step::Show { shows: Some(_), .. }
                | Step::Family(
                    Control::Rest | Control::Breathe | Control::End | Control::EndUnlessJump,
                ) => true,
                Step::Show { shows: None, .. }
                | Step::Goto(_)
                | Step::Repeat { .. }
                | Step::Signal(_)
                | Step::Spawn(_)
                | Step::End => false,
            });
        }
    }
}

fn word(rom: Lorom<'_>, bank: u8, offset: u16) -> u16 {
    let bytes = rom
        .read(RomAddress::new(bank, offset), 2)
        .expect("content word unavailable");
    u16::from_le_bytes(bytes.try_into().expect("content word width"))
}

fn pickup(rom: Lorom<'_>, header: u16) -> Pickup {
    let list = word(rom, 0x84, header.wrapping_add(2));
    let bytes = rom
        .read(RomAddress::new(0x84, list), 0x100)
        .expect("item content unavailable");
    let start = bytes
        .windows(4)
        .position(|part| part == [0x99, 0x88, 0xDD, 0x8B])
        .expect("item collection content prefix")
        .saturating_add(5);
    let at = if bytes.get(start..start.saturating_add(2)) == Some(&[0x9D, 0xE2]) {
        start.saturating_add(2)
    } else {
        start
    };
    let [code_lo, code_hi, argument_lo, argument_hi]: [u8; 4] = bytes
        .get(at..at.saturating_add(4))
        .expect("item pickup operand")
        .try_into()
        .unwrap();
    let argument = u16::from_le_bytes([argument_lo, argument_hi]);
    let tank = |supply| Pickup::Tank {
        supply,
        amount: argument,
    };
    match u16::from_le_bytes([code_lo, code_hi]) {
        0x88B0 => Pickup::Beam(match argument {
            0x0001 => Beam::Wave,
            0x0002 => Beam::Ice,
            0x0004 => Beam::Spazer,
            0x0008 => Beam::Plasma,
            0x1000 => Beam::Charge,
            _ => panic!("single known beam pickup"),
        }),
        0x88F3 | 0x891A | 0x8941 => Pickup::Item(match argument {
            0x0001 => Item::VariaSuit,
            0x0002 => Item::SpringBall,
            0x0004 => Item::MorphBall,
            0x0008 => Item::ScrewAttack,
            0x0020 => Item::GravitySuit,
            0x0100 => Item::HiJumpBoots,
            0x0200 => Item::SpaceJump,
            0x1000 => Item::Bombs,
            0x2000 => Item::SpeedBooster,
            0x4000 => Item::GrappleBeam,
            0x8000 => Item::XRayScope,
            _ => panic!("single known item pickup"),
        }),
        0x8968 => tank(Supply::Energy),
        0x8986 => tank(Supply::Reserve),
        0x89A9 => tank(Supply::Ammo(Ammo::Missiles)),
        0x89D2 => tank(Supply::Ammo(Ammo::SuperMissiles)),
        0x89FB => tank(Supply::Ammo(Ammo::PowerBombs)),
        _ => panic!("known pickup content"),
    }
}

struct Population {
    rooms: Vec<RoomKey>,
    items: BTreeMap<LocationId, Pickup>,
}

fn population(image: Lorom<'_>) -> Population {
    let mut seen = BTreeSet::new();
    let mut rooms = Vec::new();
    let mut items = BTreeMap::new();
    let mut todo = Vec::from([0x91F8, 0xDF45]);
    while let Some(pointer) = todo.pop() {
        if seen.contains(&pointer) || !(0x91F8..0xE82C).contains(&pointer) {
            continue;
        }
        let key = RoomKey::from_room_pointer(pointer);
        let room = decode(image, key).expect("room content unavailable");
        seen.insert(pointer);
        rooms.push(key);
        for entry in room.states().flat_map(|(_, state)| &state.plms.entries) {
            collect_pickup(image, *entry, &mut items);
        }
        collect_destinations(image, room.doors.at.offset, &mut todo);
    }
    Population { rooms, items }
}

fn collect_pickup(image: Lorom<'_>, entry: PlmEntry, items: &mut BTreeMap<LocationId, Pickup>) {
    let (PlmKind::Item(_, argument) | PlmKind::Unmodelled { argument, .. }) = entry.kind else {
        return;
    };
    let kind = entry.kind.id();
    if !(0xEED7..=0xEFCF).contains(&kind) {
        return;
    }
    let item = pickup(image, kind);
    if let Some(previous) = items.insert(LocationId(argument), item) {
        assert!(previous == item, "one pickup kind per location");
    }
}

fn collect_destinations(image: Lorom<'_>, door_list: u16, todo: &mut Vec<u16>) {
    for place in 0_u16..64 {
        let door = word(image, 0x8F, door_list.wrapping_add(place.wrapping_mul(2)));
        if !(0x88FC..0xAC00).contains(&door) {
            break;
        }
        let destination = word(image, 0x83, door);
        if destination != 0 {
            todo.push(destination);
        }
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn all_room_versions_decode() {
    let rom = player_rom();
    let population = population(rom.lorom());
    let states = |keys: &[RoomKey]| {
        keys.iter()
            .map(|&key| {
                decode(rom.lorom(), key)
                    .expect("room version content")
                    .states()
                    .count()
            })
            .sum::<usize>()
    };
    assert_eq!(population.rooms.len(), 261);
    assert_eq!(states(&population.rooms), 322);
    assert_eq!(states(&[0xB3E1, 0xE82C].map(RoomKey::from_room_pointer)), 2);
}

#[test]
#[ignore = "requires the player's ROM"]
fn all_placed_items_count_a_hundred_percent() {
    use game::production::{Content, Production, Selection, System};

    use session::progress::{Progress, Report, Rules};
    let rom = player_rom();
    let population = population(rom.lorom());
    let mut tanks = BTreeMap::<String, (usize, BTreeSet<u16>)>::new();
    let mut one_off = 0_usize;
    for item in population.items.values() {
        match *item {
            Pickup::Tank { supply, amount } => {
                let (count, amounts) = tanks.entry(format!("{supply:?}")).or_default();
                *count = count.saturating_add(1);
                amounts.insert(amount);
            }
            Pickup::Item(_) | Pickup::Beam(_) => one_off = one_off.saturating_add(1),
        }
    }
    let tank =
        |supply: Supply, count, amount| (format!("{supply:?}"), (count, BTreeSet::from([amount])));
    assert_eq!(population.items.len(), 100);
    assert_eq!(one_off, 16);
    assert_eq!(
        tanks,
        BTreeMap::from([
            tank(Supply::Energy, 14, 100),
            tank(Supply::Reserve, 4, 100),
            tank(Supply::Ammo(Ammo::Missiles), 46, 5),
            tank(Supply::Ammo(Ammo::SuperMissiles), 10, 5),
            tank(Supply::Ammo(Ammo::PowerBombs), 10, 5)
        ])
    );
    let mut production = Production::admit_world(
        game::State {
            progress: Some(Progress::default()),
            ..game::State::default()
        },
        Selection::from_fn(|system| system == System::Progress),
        Content::default(),
        game::production::Rules {
            progress: Rules::reference(),
            ..game::production::Rules::default()
        },
    )
    .unwrap();
    let reports: Vec<_> = population
        .items
        .iter()
        .map(|(&location, &pickup)| Report::Taken {
            pickup,
            location: Some(location),
        })
        .collect();
    production.advance(reports.as_slice().into()).unwrap();
    let progress = production.world().progress.as_ref().unwrap();
    assert_eq!(progress.inventory.item_percentage(&Rules::reference()), 100);
    assert_ne!(*progress, Progress::default());
}
