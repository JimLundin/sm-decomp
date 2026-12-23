use super::{ImportFault, RoomIntake};
use crate::production::played::{departure, discovery, front_end, intro_missiles, intro_rooms};
use crate::production::{AdmissionFault, RoomAdmission, flight_admission};
use data::assets::Content;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NewGameContent {
    pub flight: Arc<flight_admission::CheckpointContent>,
    pub rooms: RoomAdmission,
    pub departure: Arc<departure::Content>,
}

pub(crate) struct PowerOnContent {
    pub opening: Arc<front_end::CheckpointContent>,
    pub continuation: NewGameContent,
}

impl PowerOnContent {
    pub(crate) fn load(assets: &Content) -> Result<Self, ImportFault> {
        let rooms = RoomAdmission::from_cartridge(assets, RoomIntake::STATION)?;
        let music = Arc::new(data::assets::music::bank().ok_or(ImportFault::Music)?);
        let format = &rooms.content().cartridge_format;
        let opening = Arc::new(front_end::CheckpointContent {
            format: format.clone(),
            scenes: front_end::Content {
                music: Arc::clone(&music),
                intro: assets.scenes.intro.scene.clone(),
                actors: Some(actors(assets, &rooms)?),
            },
        });
        let flight = flight_admission::CheckpointContent::from_cartridge(assets, music);
        Ok(Self {
            opening,
            continuation: NewGameContent {
                flight,
                rooms,
                departure: Arc::new(departure::Content::from_cartridge(assets)),
            },
        })
    }
}

impl flight_admission::CheckpointContent {
    #[must_use]
    pub fn from_cartridge(assets: &Content, music: Arc<sound::MusicBank>) -> Arc<Self> {
        Arc::new(Self::new(
            assets.scenes.flight.clone(),
            crate::exact::save_files::Format(assets.save.clone()),
            flight_admission::Rules::REFERENCE,
            music,
        ))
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
