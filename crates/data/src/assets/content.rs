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
    pub flight: flight::Scene,
    pub explosion: explosion::Station,
    pub zebes: zebes::Zebes,
    pub discovery: discovery::Scene,
    pub flashback: flashback::Scene,
    pub demo: playback::ScenePad,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Ceres {
    pub graphics: std::sync::Arc<RoomGraphics>,
    pub wall_jump_dust: samus::WallJumpDustArt,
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
    AreaMap(crate::room::Area),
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
        self.screens.validate()?;
        self.scenes.intro_rooms.validate()?;
        self.ceres.graphics.standard.validate()?;
        let beam = &self.ceres.graphics.beam;
        if beam.0.len() != landing_site::BEAM_TILES || !beam.fits_4bpp() {
            return Err(InvalidContent::ArrivalBeam);
        }
        let overlay = &self.ceres.graphics.shaft.overlay;
        if overlay.0.len() != shaft::OVERLAY_TILES || !overlay.fits_4bpp() {
            return Err(InvalidContent::ShaftOverlayTiles);
        }
        if self.ceres.graphics.shaft_effects.len() != shaft::EFFECT_CELLS {
            return Err(InvalidContent::ShaftEffects);
        }
        self.ceres.flyby.art.validate()?;
        self.scenes.flashback.validate()?;
        self.scenes.zebes.validate()?;
        self.scenes.explosion.art.validate()?;
        if self.save.completed == self.save.incomplete
            || self.save.projection.iter().map(Vec::len).sum::<usize>() != save_files::PACKED_BYTES
        {
            return Err(InvalidContent::Save);
        }
        if !self.ceres.warning.english.is_admissible() {
            return Err(InvalidContent::Warning);
        }
        validate_overlays(&self.looks, &self.ceres)?;
        self.projectiles
            .validate()
            .map_err(InvalidContent::Projectile)?;
        if !self.intro_missile.fits() {
            return Err(InvalidContent::IntroMissile);
        }
        self.scenes
            .discovery
            .validate_pictures()
            .map_err(|_| InvalidContent::Discovery)?;
        self.sound.fits().map_err(|_| InvalidContent::Audio)?;
        ::sound::Admission {
            timbres: self.sound.instruments.len(),
            echo_delay: self.sound.echo_delay,
        }
        .content(&self.sound.content)
        .map_err(|_| InvalidContent::Audio)?;
        Ok(())
    }
}

fn validate_overlays(looks: &Looks, ceres: &Ceres) -> Result<(), InvalidContent> {
    for step in &looks.overlay_program.rows().0 {
        if let types::program::Step::Show { shows, .. } = step
            && !ceres
                .graphics
                .shaft
                .overlays
                .iter()
                .any(|(figure, drawing)| figure == shows && !drawing.pieces().is_empty())
        {
            return Err(InvalidContent::ShaftOverlay);
        }
    }
    Ok(())
}

impl Rooms {
    fn validate(&self) -> Result<(), InvalidContent> {
        self.world.validate().map_err(InvalidContent::World)?;
        self.starts.validate()?;
        if !matches!(self.starts.station_start().and_then(|place| place.room), Some(room) if self.world.room(room).is_some())
        {
            return Err(InvalidContent::NamedStart(types::NamedStart::StationStart));
        }
        if let Some(place) = self.starts.places.iter().find(|place| {
            matches!(place.room, Some(room) if world::rooms::name(room).is_none())
                || matches!(place.doorway, Some(door) if world::doorways::name(door).is_none())
        }) {
            return Err(InvalidContent::Start(place.key));
        }
        if !self.reactions.links_resolve() {
            return Err(InvalidContent::Reaction);
        }
        if let Some(id) = tilesets::TILESETS
            .ids()
            .find(|&id| !matches!(self.tilesets.get(id), Some(tileset) if tileset.id == id))
        {
            return Err(InvalidContent::Tileset(id));
        }
        if let Some(extra) = self.tilesets.sets.get(tilesets::TILESETS.names().len()) {
            return Err(InvalidContent::Tileset(extra.id));
        }
        if let Some(id) = actors::SPECIES
            .ids()
            .find(|&id| !matches!(self.actors.species(id), Some(species) if species.id == id))
        {
            return Err(InvalidContent::Species(id));
        }
        if let Some(extra) = self.actors.species.get(actors::SPECIES.names().len()) {
            return Err(InvalidContent::Species(extra.id));
        }
        for doorway in self.world.doorways() {
            validate_doorway(doorway)?;
        }
        if let Some(id) = world::rooms::LOADED
            .into_iter()
            .find(|&id| self.world.room(id).is_none())
        {
            return Err(InvalidContent::Room(id));
        }
        for room in self.world.rooms() {
            self.validate_room(room)?;
        }
        Ok(())
    }

    fn validate_room(&self, room: &world::Room) -> Result<(), InvalidContent> {
        if !world::rooms::LOADED.contains(&room.id) {
            return Err(InvalidContent::Room(room.id));
        }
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
        let screens =
            usize::from(u16::from(room.size.width).saturating_mul(u16::from(room.size.height)));
        if screens == 0
            || version.level.len() != room.size.blocks()
            || version.scrolls.len() < screens
        {
            return Err(InvalidContent::RoomGeometry(room.id, index));
        }
        if !matches!(self.tilesets.get(version.tileset), Some(set) if set.id == version.tileset) {
            return Err(InvalidContent::Tileset(version.tileset));
        }
        let mut species = version.enemies.iter().map(|entry| entry.species).chain(
            version
                .population
                .iter()
                .filter_map(|entry| other_species(entry.family)),
        );
        if let Some(id) = species.find(|&id| self.actors.species(id).is_none()) {
            return Err(InvalidContent::Species(id));
        }
        Ok(())
    }
}

const fn other_species(family: world::ActorFamily) -> Option<crate::id::SpeciesId> {
    let world::ActorFamily::Other { species, .. } = family else {
        return None;
    };
    Some(crate::id::SpeciesId(species.0))
}

fn validate_doorway(doorway: &world::Doorway) -> Result<(), InvalidContent> {
    if world::doorways::name(doorway.id).is_none() {
        return Err(InvalidContent::Doorway(doorway.id));
    }
    if world::rooms::name(doorway.room).is_none() {
        return Err(InvalidContent::Room(doorway.room));
    }
    Ok(())
}

impl Screens {
    fn validate(&self) -> Result<(), InvalidContent> {
        if let Some((_, entry)) = self.maps.0.iter().enumerate().find(|(index, entry)| {
            !map::MAPPED_AREAS.contains(&entry.area)
                || self
                    .maps
                    .0
                    .iter()
                    .take(*index)
                    .any(|earlier| earlier.area == entry.area)
                || entry.pictures.len()
                    != usize::from(map::MAP_PICTURE_COLUMNS)
                        .wrapping_mul(usize::from(map::MAP_ROWS))
        }) {
            return Err(InvalidContent::AreaMap(entry.area));
        }
        if let Some(area) = map::MAPPED_AREAS
            .into_iter()
            .find(|&area| !self.maps.0.iter().any(|entry| entry.area == area))
        {
            return Err(InvalidContent::AreaMap(area));
        }
        Ok(())
    }
}
