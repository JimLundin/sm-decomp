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
    FlightTiles,
    FlightLetter,
    FlightEffect(render::colour_effects::ColourEffectRef),
}

impl MissingArt {
    fn remove(self, content: &mut data::assets::Content) {
        match self {
            Self::ShaftOverlay => content.ceres.graphics.shaft.overlay.0.clear(),
            Self::ShaftEffects => content.ceres.graphics.shaft_effects.clear(),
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
            Self::ArrivalBeam => content.ceres.graphics.beam.0.clear(),
            Self::ZebesPlanet => remove_zebes_planet(content),
            Self::FlightLetter => content.scenes.flight.art.letters.clear(),
            Self::FlightTiles => {
                let data::assets::art::TileSheet(tiles) =
                    &mut content.scenes.flight.art.sprite_tiles;
                tiles.clear();
            }
            Self::FlightEffect(reference) => {
                let _ = content.scenes.flight.art.effects.remove(&reference);
            }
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
        .retain(|binding| binding.picture != planet);
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_pinned_cartridge_supplies_the_required_content() {
    use data::cache::Fault;
    use game::content::LoadFault;

    let content = import::content(&player_rom()).unwrap().content;
    let directory = tempfile::tempdir().unwrap();
    let installer = Installer::new(directory.path().join("base.sm-content"), &content);
    assert_eq!(installer.installed(&content), None);
    let mut changed = content.clone();
    let data::assets::art::TileSheet(beam) = &mut changed.ceres.graphics.beam;
    let first_byte = beam
        .first_mut()
        .and_then(|data::assets::art::Tile(rows)| rows.first_mut())
        .and_then(|row| row.first_mut())
        .expect("a beam tile");
    *first_byte ^= 1;
    assert_eq!(
        installer.installed(&changed),
        Some(LoadFault::Base(Fault::Fingerprint))
    );
    reject_missing(&installer, &content);
}

fn reject_missing(installer: &Installer, content: &data::assets::Content) {
    use data::assets::InvalidContent;
    let reject = |missing, expected| installer.reject(content, missing, expected);
    reject(MissingArt::ShaftOverlay, InvalidContent::ShaftOverlayTiles);
    reject(MissingArt::ShaftEffects, InvalidContent::ShaftEffects);
    reject(MissingArt::FlybyBaby, InvalidContent::FlybyBaby(1));
    reject(MissingArt::FlybyWing, InvalidContent::FlybyWings(0));
    reject(
        MissingArt::FlashbackBrain,
        InvalidContent::FlashbackBrain(scenes::flashback::ClipImage(1)),
    );
    reject(MissingArt::ArrivalBeam, InvalidContent::ArrivalBeam);
    reject(MissingArt::FlightTiles, InvalidContent::FlightTiles);
    reject(MissingArt::FlightLetter, InvalidContent::FlightLetter);
    let flight = &content.scenes.flight.scene.turn;
    for reference in [flight.engine_accent, flight.navigation_light] {
        reject(
            MissingArt::FlightEffect(reference),
            InvalidContent::FlightEffects,
        );
    }
    let planet = content.scenes.zebes.scene.planet.planet.picture;
    reject(
        MissingArt::ZebesPlanet,
        InvalidContent::ZebesPicture(planet),
    );
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Envelope {
    magic: [u8; 8],
    rom: [u8; 32],
    schema: [u8; 32],
    importer: u32,
    payload: Vec<u8>,
}

struct Installer {
    path: std::path::PathBuf,
    magic: [u8; 8],
    rom: [u8; 32],
    schema: [u8; 32],
    importer: u32,
}

impl Installer {
    fn new(path: std::path::PathBuf, content: &data::assets::Content) -> Self {
        let Envelope {
            magic,
            rom,
            schema,
            importer,
            payload,
        } = canonical::from_bytes(&data::cache::encode(content).unwrap()).unwrap();
        drop(payload);
        Self {
            path,
            magic,
            rom,
            schema,
            importer,
        }
    }

    fn installed(&self, trial: &data::assets::Content) -> Option<game::content::LoadFault> {
        let candidate = Envelope {
            magic: self.magic,
            rom: self.rom,
            schema: self.schema,
            importer: self.importer,
            payload: canonical::try_to_bytes(trial).unwrap().into_vec(),
        };
        std::fs::write(
            &self.path,
            canonical::try_to_bytes(&candidate).unwrap().as_slice(),
        )
        .unwrap();
        game::production::Production::load(&self.path, None).err()
    }

    fn reject(
        &self,
        content: &data::assets::Content,
        missing: MissingArt,
        expected: data::assets::InvalidContent,
    ) {
        use data::cache::Fault;
        let mut trial = content.clone();
        missing.remove(&mut trial);
        assert_eq!(data::cache::encode(&trial), Err(Fault::Content(expected)));
        assert_eq!(
            self.installed(&trial),
            Some(game::content::LoadFault::Base(Fault::Content(expected)))
        );
    }
}

#[test]
#[ignore = "requires the player's ROM"]
fn every_selectable_pose_has_a_unique_valid_clip() {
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
        let types::program::Program(rows) = clip.program();
        for (index, row) in (0..=u8::MAX).zip(rows) {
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
            assert_eq!(clip_row(clip, row), ClipRow::Shown);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum ClipRow {
    Shown,
    HiddenTarget,
    Unselectable,
}

fn clip_row(
    clip: &player::appearance::Clip,
    row: &types::program::Step<player::appearance::AppearanceProgram>,
) -> ClipRow {
    use player::appearance::Control;
    use types::program::Step;
    let shown = |step| clip.hold(step).is_some();
    match row {
        &Step::Family(Control::Again(to)) => {
            if shown(to) {
                ClipRow::Shown
            } else {
                ClipRow::HiddenTarget
            }
        }
        &Step::Family(Control::Branch(branch)) => {
            if shown(branch.spin) && shown(branch.space_jump) && shown(branch.screw_attack) {
                ClipRow::Shown
            } else {
                ClipRow::HiddenTarget
            }
        }
        Step::Show { shows: Some(_), .. }
        | Step::Family(Control::Rest | Control::Breathe | Control::End | Control::EndUnlessJump) => {
            ClipRow::Shown
        }
        Step::Show { shows: None, .. }
        | Step::Goto(_)
        | Step::Repeat { .. }
        | Step::Signal(_)
        | Step::Spawn(_)
        | Step::End => ClipRow::Unselectable,
    }
}

fn word(rom: Lorom<'_>, bank: u8, offset: u16) -> u16 {
    let bytes = rom
        .read(RomAddress::new(bank, offset), 2)
        .expect("content word unavailable");
    u16::from_le_bytes(bytes.try_into().expect("content word width"))
}

fn pickup(rom: Lorom<'_>, header: u16) -> Pickup {
    let [code_lo, code_hi, argument_lo, argument_hi] = pickup_operand(rom, header);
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

fn pickup_operand(rom: Lorom<'_>, header: u16) -> [u8; 4] {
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
    bytes
        .get(at..at.saturating_add(4))
        .expect("item pickup operand")
        .try_into()
        .unwrap()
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

#[derive(Default)]
struct Population {
    rooms: Vec<RoomKey>,
    items: BTreeMap<LocationId, Pickup>,
    seen: BTreeSet<u16>,
}

fn population(image: Lorom<'_>) -> Population {
    [0xDF45, 0x91F8]
        .into_iter()
        .fold(Population::default(), |found, at| visit(image, found, at))
}

fn visit(image: Lorom<'_>, mut found: Population, pointer: u16) -> Population {
    if found.seen.contains(&pointer) || !(0x91F8..0xE82C).contains(&pointer) {
        found
    } else {
        let key = RoomKey::from_room_pointer(pointer);
        let room = decode(image, key).expect("room content unavailable");
        let _ = found.seen.insert(pointer);
        found.rooms.push(key);
        for &entry in room
            .states()
            .into_iter()
            .flat_map(|state| &state.plms.entries)
        {
            collect_pickup(image, entry, &mut found.items);
        }
        destinations(image, room.doors.at.offset)
            .into_iter()
            .rev()
            .fold(found, |next, destination| visit(image, next, destination))
    }
}

fn collect_pickup(image: Lorom<'_>, entry: PlmEntry, items: &mut BTreeMap<LocationId, Pickup>) {
    match entry.kind {
        PlmKind::Item(_, argument) | PlmKind::Unmodelled { argument, .. } => {
            add_pickup(image, entry.kind.id(), argument, items);
        }
        PlmKind::Scroll(_) | PlmKind::Extension(_) => {}
    }
}

fn add_pickup(
    image: Lorom<'_>,
    kind: u16,
    argument: u16,
    items: &mut BTreeMap<LocationId, Pickup>,
) {
    if (0xEED7..=0xEFCF).contains(&kind) {
        let item = pickup(image, kind);
        if let Some(previous) = items.insert(LocationId(argument), item) {
            assert_eq!(previous, item, "one pickup kind per location");
        }
    }
}

fn destinations(image: Lorom<'_>, door_list: u16) -> Vec<u16> {
    (0_u16..64)
        .map(|place| word(image, 0x8F, door_list.wrapping_add(place.wrapping_mul(2))))
        .take_while(|door| (0x88FC..0xAC00).contains(door))
        .map(|door| word(image, 0x83, door))
        .filter(|&destination| destination != 0)
        .collect()
}

fn room_states(rom: &Rom, keys: &[RoomKey]) -> usize {
    keys.iter().map(|&key| version_states(rom, key)).sum()
}

fn version_states(rom: &Rom, key: RoomKey) -> usize {
    decode(rom.lorom(), key)
        .expect("room version content")
        .states()
        .len()
}

#[test]
#[ignore = "requires the player's ROM"]
fn all_room_versions_decode() {
    let rom = player_rom();
    let population = population(rom.lorom());
    assert_eq!(population.rooms.len(), 261);
    assert_eq!(room_states(&rom, &population.rooms), 322);
    assert_eq!(
        room_states(&rom, &[0xB3E1, 0xE82C].map(RoomKey::from_room_pointer)),
        2
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn all_placed_items_count_a_hundred_percent() {
    let rom = player_rom();
    let population = population(rom.lorom());
    check_placed_tanks(&population);
    check_item_percentage(&population);
}

fn check_placed_tanks(population: &Population) {
    let tanks = population
        .items
        .values()
        .copied()
        .fold(BTreeMap::new(), tally_tank);
    let one_off = population
        .items
        .values()
        .filter(|item| matches!(item, Pickup::Item(_) | Pickup::Beam(_)))
        .count();
    let tallied = |supply: Supply| tanks.get(&format!("{supply:?}"));
    let tally = |count, amount| TankTally {
        count,
        amounts: BTreeSet::from([amount]),
    };
    assert_eq!(population.items.len(), 100);
    assert_eq!(one_off, 16);
    assert_eq!(tanks.len(), 5);
    assert_eq!(tallied(Supply::Energy), Some(&tally(14, 100)));
    assert_eq!(tallied(Supply::Reserve), Some(&tally(4, 100)));
    assert_eq!(tallied(Supply::Ammo(Ammo::Missiles)), Some(&tally(46, 5)));
    assert_eq!(
        tallied(Supply::Ammo(Ammo::SuperMissiles)),
        Some(&tally(10, 5))
    );
    assert_eq!(tallied(Supply::Ammo(Ammo::PowerBombs)), Some(&tally(10, 5)));
}

fn check_item_percentage(population: &Population) {
    use game::production::{Content, Production, System};

    use session::progress::{Progress, Report, Rules};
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
    assert_ne!(progress, &Progress::default());
}

#[derive(Debug, Default, PartialEq, Eq)]
struct TankTally {
    count: usize,
    amounts: BTreeSet<u16>,
}

fn tally_tank(mut tanks: BTreeMap<String, TankTally>, item: Pickup) -> BTreeMap<String, TankTally> {
    match item {
        Pickup::Tank { supply, amount } => {
            let name = format!("{supply:?}");
            let TankTally { count, amounts } = tanks.remove(&name).unwrap_or_default();
            let _ = tanks.insert(
                name,
                TankTally {
                    count: count.saturating_add(1),
                    amounts: amounts.into_iter().chain([amount]).collect(),
                },
            );
            tanks
        }
        Pickup::Item(_) | Pickup::Beam(_) => tanks,
    }
}
