mod art_round_trip;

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

enum MissingArt {
    ShaftOverlay,
    ShaftEffects,
    FlybyBaby,
    FlybyWing,
    FlashbackBrain,
    ArrivalBeam,
    ZebesPlanet,
}

impl MissingArt {
    fn remove(self, content: &mut data::assets::Content) {
        match self {
            Self::ShaftOverlay => std::sync::Arc::make_mut(&mut content.ceres.graphics)
                .shaft
                .overlay
                .0
                .clear(),
            Self::ShaftEffects => std::sync::Arc::make_mut(&mut content.ceres.graphics)
                .shaft_effects
                .clear(),
            Self::FlybyBaby => content
                .ceres
                .flyby
                .art
                .baby
                .get_mut(1)
                .expect("a second flyby baby picture")
                .clear(),
            Self::FlybyWing => content
                .ceres
                .flyby
                .art
                .wings
                .get_mut(0)
                .and_then(|wing| wing.get_mut(1))
                .expect("a second picture of the first flyby wing")
                .tiles
                .clear(),
            Self::FlashbackBrain => content.scenes.flashback.art.brain.clear(),
            Self::ArrivalBeam => std::sync::Arc::make_mut(&mut content.ceres.graphics)
                .beam
                .0
                .clear(),
            Self::ZebesPlanet => remove_zebes_planet(content),
        }
    }
}

fn remove_zebes_planet(content: &mut data::assets::Content) {
    let planet = content.scenes.zebes.scene.planet.planet.picture;
    content
        .scenes
        .zebes
        .art
        .pictures
        .retain(|&(id, _)| id != planet);
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_pinned_cartridge_supplies_the_required_content() {
    use data::assets::InvalidContent;
    use data::cache::{Fault, encode};

    use game::content::LoadFault;
    use game::production::Production;
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Envelope {
        magic: [u8; 8],
        rom: [u8; 32],
        schema: [u8; 32],
        importer: u32,
        payload: Vec<u8>,
    }

    let content = import::content(&player_rom()).unwrap().content;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("base.sm-content");
    let Envelope {
        magic,
        rom,
        schema,
        importer,
        payload,
    } = canonical::from_bytes(&encode(&content).unwrap()).unwrap();
    drop(payload);
    let installed = |trial: &data::assets::Content| {
        let candidate = Envelope {
            magic,
            rom,
            schema,
            importer,
            payload: canonical::try_to_bytes(trial).unwrap().into_vec(),
        };
        std::fs::write(
            &path,
            canonical::try_to_bytes(&candidate).unwrap().as_slice(),
        )
        .unwrap();
        Production::load(&path, None).err()
    };
    assert_eq!(installed(&content), None);
    let mut changed = content.clone();
    std::sync::Arc::make_mut(&mut changed.ceres.graphics).beam.0[0].0[0][0] ^= 1;
    assert_eq!(
        installed(&changed),
        Some(LoadFault::Base(Fault::Fingerprint))
    );
    let reject = |missing: MissingArt, expected| {
        let mut trial = content.clone();
        missing.remove(&mut trial);
        assert_eq!(encode(&trial), Err(Fault::Content(expected)));
        assert_eq!(
            installed(&trial),
            Some(LoadFault::Base(Fault::Content(expected)))
        );
    };
    reject(MissingArt::ShaftOverlay, InvalidContent::ShaftOverlayTiles);
    reject(MissingArt::ShaftEffects, InvalidContent::ShaftEffects);
    reject(MissingArt::FlybyBaby, InvalidContent::FlybyBaby(1));
    reject(MissingArt::FlybyWing, InvalidContent::FlybyWings(0));
    reject(
        MissingArt::FlashbackBrain,
        InvalidContent::FlashbackBrain(scenes::flashback::ClipImage(1)),
    );
    reject(MissingArt::ArrivalBeam, InvalidContent::ArrivalBeam);
    let planet = content.scenes.zebes.scene.planet.planet.picture;
    reject(
        MissingArt::ZebesPlanet,
        InvalidContent::ZebesPicture(planet),
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_selectable_pose_has_a_unique_valid_clip() {
    use player::appearance::Control;
    use types::program::Step;
    let rom = player_rom();
    let import::ImportedContent {
        content: assets,
        places,
    } = import::content(&rom).unwrap();
    let clips = places.samus_clips;
    let poses = clips.poses();
    assert_eq!(poses.len(), data::assets::samus::map::MAP.len());
    for (at, imported) in poses.iter().enumerate() {
        assert_eq!(
            poses
                .iter()
                .skip(at.saturating_add(1))
                .position(|other| other.figure == imported.figure),
            None,
            "pose {at} figure is shared by a later pose"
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
            assert_eq!(
                ids.flatten().find(|id| usize::from(id.0) >= uploads.len()),
                None,
                "frame tile beyond the uploads"
            );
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
        0x88B0 => Some(Pickup::Beam(
            beam_pickup(argument).expect("single known beam pickup"),
        )),
        0x88F3 | 0x891A | 0x8941 => Some(Pickup::Item(
            item_pickup(argument).expect("single known item pickup"),
        )),
        0x8968 => Some(tank(Supply::Energy)),
        0x8986 => Some(tank(Supply::Reserve)),
        0x89A9 => Some(tank(Supply::Ammo(Ammo::Missiles))),
        0x89D2 => Some(tank(Supply::Ammo(Ammo::SuperMissiles))),
        0x89FB => Some(tank(Supply::Ammo(Ammo::PowerBombs))),
        _ => None,
    }
    .expect("known pickup content")
}

const fn beam_pickup(argument: u16) -> Option<Beam> {
    match argument {
        0x0001 => Some(Beam::Wave),
        0x0002 => Some(Beam::Ice),
        0x0004 => Some(Beam::Spazer),
        0x0008 => Some(Beam::Plasma),
        0x1000 => Some(Beam::Charge),
        _ => None,
    }
}

const fn item_pickup(argument: u16) -> Option<Item> {
    match argument {
        0x0001 => Some(Item::VariaSuit),
        0x0002 => Some(Item::SpringBall),
        0x0004 => Some(Item::MorphBall),
        0x0008 => Some(Item::ScrewAttack),
        0x0020 => Some(Item::GravitySuit),
        0x0100 => Some(Item::HiJumpBoots),
        0x0200 => Some(Item::SpaceJump),
        0x1000 => Some(Item::Bombs),
        0x2000 => Some(Item::SpeedBooster),
        0x4000 => Some(Item::GrappleBeam),
        0x8000 => Some(Item::XRayScope),
        _ => None,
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
        let _ = seen.insert(pointer);
        rooms.push(key);
        for &entry in room
            .states()
            .into_iter()
            .flat_map(|state| &state.plms.entries)
        {
            collect_pickup(image, entry, &mut items);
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
    if (0xEED7..=0xEFCF).contains(&kind) {
        let item = pickup(image, kind);
        if let Some(previous) = items.insert(LocationId(argument), item) {
            assert_eq!(previous, item, "one pickup kind per location");
        }
    }
}

fn collect_destinations(image: Lorom<'_>, door_list: u16, todo: &mut Vec<u16>) {
    todo.extend(
        (0_u16..64)
            .map(|place| word(image, 0x8F, door_list.wrapping_add(place.wrapping_mul(2))))
            .take_while(|door| (0x88FC..0xAC00).contains(door))
            .map(|door| word(image, 0x83, door))
            .filter(|&destination| destination != 0),
    );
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
                    .len()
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
    use game::production::{Content, Production, System};

    use session::progress::{Progress, Report, Rules};
    let rom = player_rom();
    let population = population(rom.lorom());
    let mut tanks = BTreeMap::<String, (usize, BTreeSet<u16>)>::new();
    let mut one_off = 0_usize;
    for item in population.items.values() {
        match item {
            &Pickup::Tank { supply, amount } => {
                let (count, amounts) = tanks.entry(format!("{supply:?}")).or_default();
                *count = count.saturating_add(1);
                let _ = amounts.insert(amount);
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
        types::set_of([System::Progress]),
        Content::default(),
        game::production::Rules {
            progress: Rules::reference(),
            ..game::production::Rules::default()
        },
    )
    .unwrap();
    let reports: Vec<Report> = population
        .items
        .iter()
        .map(|(&location, &pickup)| Report::Taken {
            pickup,
            location: Some(location),
        })
        .collect();
    let _ = production.advance(reports.as_slice().into()).unwrap();
    let progress = production.world().progress.as_ref().unwrap();
    assert_eq!(progress.inventory.item_percentage(&Rules::reference()), 100);
    assert_ne!(*progress, Progress::default());
}
