use super::{
    actors, art, audio, countdown, discovery, explosion, flashback, flight, hud, intro,
    landing_site, playback, projectile, ridley_flyby, ridley_picture, ridley_ribs, ridley_warning,
    room_effects, samus, shaft, start, tilesets, world, zebes,
};
use crate::{blocks, level::slope, map, save_files};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Content {
    pub rooms: Rooms,
    pub start: start::NewGame,
    pub save: save_files::Layout,
    pub screens: Screens,
    pub scenes: Scenes,
    pub samus_body: samus::body::Body,
    pub samus_poses: Vec<samus::PoseContent>,
    pub standing_samus: samus::body::Standing,
    pub ceres: Ceres,
    pub projectiles: projectile::Content,
    pub intro_missile: projectile::IntroMissile,
    pub sound: audio::ResidentAudio,
    pub looks: Looks,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rooms {
    pub world: world::World,
    pub starts: start::Starts,
    pub tilesets: tilesets::Tilesets,
    pub actors: actors::Actors,
    pub samus: samus::palettes::SamusPalettes,
    pub slopes: slope::Slopes,
    pub reactions: blocks::Reactions,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Screens {
    pub hud: hud::HudPictures,
    pub opening: start::Hud,
    pub maps: map::AreaMaps,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Scene<S, A> {
    pub scene: S,
    pub art: A,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Scenes {
    pub intro: intro::Scene,
    pub intro_rooms: intro::RoomCells,
    pub flight: flight::CeresFlight,
    pub explosion: explosion::Station,
    pub zebes: zebes::Zebes,
    pub discovery: discovery::Scene,
    pub flashback: flashback::Scene,
    pub demo: playback::ScenePad,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ceres {
    pub graphics: RoomGraphics,
    pub wall_jump_dust: samus::JumpDustArt,
    pub shaft_burst: room_effects::ShaftBurst,
    pub flyby: ridley_flyby::Flyby,
    pub warning: ridley_warning::Art,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Looks {
    pub depths: actors::DrawingDepths,
    pub clock: countdown::Figures,
    pub door_program: ::actors::door::DoorProgram,
    pub overlay_program: ::actors::shaft::overlay::OverlayProgram,
    pub pad_program: ::actors::shaft::pad::PadProgram,
    pub shaft_vents: ::actors::vent::VentContent,
    pub ridley: ridley_picture::Art,
    pub ridley_ribs: ridley_ribs::Art,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomGraphics {
    pub standard: landing_site::Graphics,
    pub beam: art::TileSheet,
    pub shaft: shaft::Shaft,
    pub shaft_effects: Vec<art::Cell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvalidContent {
    World(world::Inconsistent),
    Room(rooms::loader::RoomId),
    RoomGeometry(rooms::loader::RoomId, usize),
    Doorway(types::DoorwayId),
    Tileset(rooms::loader::TilesetId),
    Species(crate::id::SpeciesId),
    Start(start::StartKey),
    NamedStart(types::NamedStart),
    SamusPose(samus::PoseContentFault),
    SamusClip(player::appearance::Figure),
    BodyFrame(player::appearance::BodyLook),
    StandingLook(player::appearance::StandingLook),
    StandingStrip(samus::body::StandingStripId),
    Reaction,
    Save,
    Warning,
    ShaftOverlay,
    ShaftOverlayTiles,
    ShaftEffects,
    FlashbackBrain(scenes::flashback::ClipImage),
    FlashbackRing(scenes::flashback::ClipImage),
    SmallBurst(scenes::flashback::ClipImage),
    LargeBurst(scenes::flashback::ClipImage),
    FlybyBaby(usize),
    FlybyWings(usize),
    StandardBackground,
    StandardSprites,
    ArrivalBeam,
    ZebesPicture(zebes::SpritePictureRef),
    ZebesMap,
    ZebesTiles,
    FlightTiles,
    FlightEffects,
    StationMap,
    StationTiles,
    Projectile(projectile::Invalid),
    IntroMissile,
    IntroRoom(::rooms::intro_rooms::state::RoomStart),
    Discovery,
    Audio,
}

impl Content {
    pub fn validate(&self) -> Result<(), InvalidContent> {
        self.rooms.validate()?;
        self.samus_body.validate()?;
        samus::PoseContent::validate(&self.samus_poses).map_err(InvalidContent::SamusPose)?;
        self.standing_samus.validate(&self.samus_body)?;
        self.scenes.intro_rooms.validate()?;
        self.ceres.graphics.validate()?;
        self.ceres.flyby.art.validate()?;
        self.scenes.flashback.validate()?;
        self.scenes
            .flight
            .art
            .validate(&self.scenes.flight.scene.turn)?;
        self.scenes.zebes.validate()?;
        self.scenes.explosion.art.validate()?;
        check_save(&self.save)?;
        check_warning(&self.ceres.warning)?;
        self.ceres
            .graphics
            .shaft
            .validate_overlays(&self.looks.overlay_program)?;
        self.projectiles
            .validate()
            .map_err(InvalidContent::Projectile)?;
        check_intro_missile(&self.intro_missile)?;
        self.scenes
            .discovery
            .validate_pictures()
            .map_err(|_| InvalidContent::Discovery)?;
        self.sound.validate()?;
        Ok(())
    }
}

impl RoomGraphics {
    fn validate(&self) -> Result<(), InvalidContent> {
        let Self {
            standard,
            beam,
            shaft,
            shaft_effects,
        } = self;
        standard.validate()?;

        if landing_site::BEAM_LAYOUT.can_accept(beam) {
            check_shaft(shaft, shaft_effects)
        } else {
            Err(InvalidContent::ArrivalBeam)
        }
    }
}

impl Rooms {
    fn validate(&self) -> Result<(), InvalidContent> {
        self.world.validate().map_err(InvalidContent::World)?;
        self.starts.validate()?;
        self.validate_start_places()?;
        check_reactions(&self.reactions)?;
        self.tilesets
            .validate_registry()
            .map_err(InvalidContent::Tileset)?;
        self.actors
            .validate_registry()
            .map_err(InvalidContent::Species)?;
        for doorway in self.world.doorways() {
            validate_doorway(doorway)?;
        }
        for id in world::rooms::LOADED {
            let _ = self.world.room(id).ok_or(InvalidContent::Room(id))?;
        }
        for room in self.world.rooms() {
            self.validate_room(room)?;
        }
        Ok(())
    }

    fn validate_start_places(&self) -> Result<(), InvalidContent> {
        let _ = self
            .starts
            .station_start()
            .and_then(|place| place.room)
            .and_then(|room| self.world.room(room))
            .ok_or(InvalidContent::NamedStart(types::NamedStart::StationStart))?;
        for place in self.starts.places() {
            place.validate_links()?;
        }
        Ok(())
    }

    fn validate_room(&self, room: &world::Room) -> Result<(), InvalidContent> {
        if world::rooms::LOADED.contains(&room.id) {
            self.validate_versions(room)
        } else {
            Err(InvalidContent::Room(room.id))
        }
    }

    fn validate_versions(&self, room: &world::Room) -> Result<(), InvalidContent> {
        let versions = room
            .conditional
            .iter()
            .map(|entry| &entry.version)
            .chain([&room.default]);
        for (index, version) in versions.enumerate() {
            self.validate_version(room, index, version)?;
        }
        Ok(())
    }

    fn validate_version(
        &self,
        room: &world::Room,
        index: usize,
        version: &world::Version,
    ) -> Result<(), InvalidContent> {
        check_geometry(room, index, version)?;
        if matches!(self.tilesets.get(version.tileset), Some(set) if set.id == version.tileset) {
            self.validate_species(version)
        } else {
            Err(InvalidContent::Tileset(version.tileset))
        }
    }

    fn validate_species(&self, version: &world::Version) -> Result<(), InvalidContent> {
        let species = version.enemies.iter().map(|entry| entry.species).chain(
            version
                .population
                .iter()
                .filter_map(|entry| other_species(entry.family)),
        );
        for id in species {
            let _ = self.actors.species(id).ok_or(InvalidContent::Species(id))?;
        }
        Ok(())
    }
}

const fn other_species(family: world::ActorFamily) -> Option<crate::id::SpeciesId> {
    let world::ActorFamily::Other {
        species: world::Species(species),
        ..
    } = family
    else {
        return None;
    };
    Some(crate::id::SpeciesId(species))
}

fn check_save(save: &save_files::Layout) -> Result<(), InvalidContent> {
    if save.completed == save.incomplete
        || save.projection.iter().map(Vec::len).sum::<usize>() != save_files::PACKED_BYTES
    {
        Err(InvalidContent::Save)
    } else {
        Ok(())
    }
}

fn check_warning(warning: &ridley_warning::Art) -> Result<(), InvalidContent> {
    if warning.english.is_admissible() {
        Ok(())
    } else {
        Err(InvalidContent::Warning)
    }
}

fn check_intro_missile(missile: &projectile::IntroMissile) -> Result<(), InvalidContent> {
    if missile.is_well_formed() {
        Ok(())
    } else {
        Err(InvalidContent::IntroMissile)
    }
}

fn check_reactions(reactions: &blocks::Reactions) -> Result<(), InvalidContent> {
    if reactions.has_valid_links() {
        Ok(())
    } else {
        Err(InvalidContent::Reaction)
    }
}

fn check_shaft(shaft: &shaft::Shaft, effects: &[art::Cell]) -> Result<(), InvalidContent> {
    if shaft::OVERLAY_LAYOUT.can_accept(&shaft.overlay) {
        check_shaft_effects(effects)
    } else {
        Err(InvalidContent::ShaftOverlayTiles)
    }
}

const fn check_shaft_effects(effects: &[art::Cell]) -> Result<(), InvalidContent> {
    if effects.len() == shaft::EFFECT_CELLS {
        Ok(())
    } else {
        Err(InvalidContent::ShaftEffects)
    }
}

fn check_geometry(
    room: &world::Room,
    index: usize,
    version: &world::Version,
) -> Result<(), InvalidContent> {
    let screens = room.size.count();
    if screens == 0 || version.level.len() != room.size.blocks() || version.scrolls.len() < screens
    {
        Err(InvalidContent::RoomGeometry(room.id, index))
    } else {
        Ok(())
    }
}

fn validate_doorway(doorway: &world::Doorway) -> Result<(), InvalidContent> {
    let _ = world::doorways::DOORWAYS
        .name(doorway.id)
        .ok_or(InvalidContent::Doorway(doorway.id))?;
    let _ = world::rooms::ROOMS
        .name(doorway.room)
        .ok_or(InvalidContent::Room(doorway.room))?;
    Ok(())
}
