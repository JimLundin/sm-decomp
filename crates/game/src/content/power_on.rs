use super::{ImportFault, RoomIntake};
use crate::production::played::{departure, discovery, front_end, intro_missiles, intro_rooms};
use crate::production::{AdmissionFault, RoomAdmission, flight_admission};
use data::assets::Content;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewGameContent {
    pub flight: Box<flight_admission::CheckpointContent>,
    pub rooms: RoomAdmission,
    pub departure: Box<departure::Content>,
}

pub(crate) struct PowerOnContent {
    pub opening: front_end::CheckpointContent,
    pub continuation: NewGameContent,
}

impl PowerOnContent {
    pub(crate) fn load(assets: &Content) -> Result<Self, ImportFault> {
        let rooms = RoomAdmission::from_cartridge(assets, RoomIntake::STATION)?;
        let music = data::assets::music::bank().ok_or(ImportFault::Music)?;
        let format = &rooms.content().cartridge_format;
        let opening = front_end::CheckpointContent {
            format: format.clone(),
            scenes: front_end::Content {
                music: data::assets::music::bank().ok_or(ImportFault::Music)?,
                intro: assets.scenes.intro.scene.clone(),
                actors: Some(actors(assets, &rooms)?),
            },
        };
        let flight = flight_admission::CheckpointContent::from_cartridge(assets, music);
        Ok(Self {
            opening,
            continuation: NewGameContent {
                flight: Box::new(flight),
                rooms,
                departure: Box::new(departure::Content::from_cartridge(assets)),
            },
        })
    }
}

impl flight_admission::CheckpointContent {
    #[must_use]
    pub fn from_cartridge(assets: &Content, music: sound::MusicBank) -> Self {
        let station = &assets.scenes.explosion.art;
        let gunship = flight_admission::Gunship {
            front: data::assets::explosion::StationMap {
                drawing: station.ship_front.clone(),
                outside: station.station_map.outside,
            },
            rear: assets.scenes.zebes.art.ship_map.clone(),
            tiles: station.plane_tiles.clone(),
        };
        Self::new(
            flight_admission::Assets {
                flight: assets.scenes.flight.clone(),
                gunship,
            },
            crate::exact::save_files::Format(assets.save.clone()),
            flight_admission::Rules::REFERENCE,
            music,
        )
    }
}

fn actors(
    assets: &Content,
    rooms: &RoomAdmission,
) -> Result<front_end::ActorsContent, ImportFault> {
    let content = rooms.content();
    let power = crate::weapons_projectiles_bridge::PowerContent::new(assets.projectiles.clone())
        .map_err(ImportFault::Weapons)?;
    Ok(front_end::ActorsContent {
        room: intro_rooms::ScopedContent {
            rooms: intro_rooms::Content::new(&content.loader),
            movement: content.movement.clone(),
            appearance: content.appearance.clone(),
        },
        rules: intro_rooms::ScopedRules {
            movement: rooms.rules().movement.clone(),
            appearance: rooms.rules().appearance.clone(),
        },
        encounter: assets.scenes.flashback.clone(),
        discovery: Some(
            discovery::Discovery::new(assets.scenes.discovery.clone())
                .map_err(|_| ImportFault::Discovery)?,
        ),
        missiles: intro_missiles::Content::new(assets.intro_missile.clone(), power)
            .map_err(|_| ImportFault::Missiles)?,
        pad: assets
            .scenes
            .demo
            .clone()
            .try_into()
            .map_err(|_| ImportFault::Admission(AdmissionFault::Playback))?,
    })
}
