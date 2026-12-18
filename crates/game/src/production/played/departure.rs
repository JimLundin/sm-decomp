use crate::exact::vram_map::{StationTarget, VideoLayout::Station, index};
mod display;
#[path = "../../frame/departure.rs"]
mod frame;
use serde::{Deserialize, Serialize};

use super::{explosion, landing_site, zebes};
use crate::production::ProductionOutputs;
use crate::state::video::{VRAM_WORDS, Video};
use ::save_files::RunSnapshot;
use flow::modes::{DepartureScene, DepartureState};
use types::DoorwayId;
use types::Parts;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub placement: landing_site::Placement,
    pub station: u16,
}

impl super::State {
    #[must_use]
    pub fn departure_room(
        &self,
        selected: &RunSnapshot,
    ) -> Option<(
        Room,
        Option<DoorwayId>,
        landing_site::Area,
        landing_site::AreaMaps,
    )> {
        let room = &self.passage.room;
        let area = room.area;
        let camera = self.camera.position();
        let samus = self.samus.movement.position;
        let stored = selected.maps[types::Area::Crateria]
            .as_slice()
            .try_into()
            .ok()?;
        Some((
            Room {
                placement: landing_site::Placement {
                    room: room.id,
                    camera: [camera.x.pixel().0, camera.y.pixel().0],
                    samus: [samus.x.pixel().0, samus.y.pixel().0],
                },
                station: self.passage.station.0,
            },
            room.entered_through,
            landing_site::Area::from(room.area),
            landing_site::AreaMaps {
                active: landing_site::ExploredMap {
                    cells: super::save_snapshot::explored(&self.hud),
                    available: self.progress.maps[area].is_known().into(),
                },
                crateria: landing_site::ExploredMap {
                    cells: data::map::MapCells::from_bitmap(stored),
                    available: selected.progress.maps_collected[types::Area::Crateria].into(),
                },
            },
        ))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    pub video: Video,
    pub room: Room,
    pub landing: landing_site::State,
    pub progress: session::progress::Progress,
    pub publication: crate::state::video::Registers,
    pub random: u16,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub station: data::assets::explosion::Station,
    pub flight: data::assets::zebes::Zebes,
    pub landing: data::assets::landing_site::Graphics,
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub station: explosion::Rules,
    pub flight: zebes::Rules,
}

impl Rules {
    pub const REFERENCE: Self = Self {
        station: explosion::Rules::REFERENCE,
        flight: zebes::Rules::REFERENCE,
    };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Shaft {
        work: crate::production::blackout::Cut,
        station: explosion::Cut,
    },
    Scene(explosion::Cut),
    Loader(landing_site::Work),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Scene {
    Station(Box<explosion::State>),
    Flight(Box<zebes::State>),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub scene: Scene,
    #[serde(with = "crate::exact::checkpoint::departure")]
    pub departure: DepartureState,
    pub carry: Carry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Intake,
    Station(explosion::Fault),
    Flight(zebes::Fault),
    Drawing,
    Landing(landing_site::Fault),
    Timing,
    LandingSiteStart,
}

impl Run {
    #[must_use]
    pub fn from_station(
        station: explosion::State,
        departure: DepartureState,
        carry: Carry,
    ) -> Self {
        Self {
            scene: Scene::Station(Box::new(station)),
            departure,
            carry,
        }
    }

    pub(in crate::production) fn validate(&self, content: &Content) -> Result<(), Fault> {
        if self.carry.video.memory.vram.len() != VRAM_WORDS || !self.carry.landing.holds_maps() {
            return Err(Fault::Intake);
        }
        match (&self.scene, self.departure.scene) {
            (Scene::Station(state), DepartureScene::Station(_)) => {
                state.validate(&content.station).map_err(Fault::Station)
            }
            (Scene::Flight(state), DepartureScene::Flight(_) | DepartureScene::Loading { .. })
                if matches!(state.flow, zebes::Flow::Loading(_)) == self.loading() =>
            {
                state.validate(&content.flight).map_err(Fault::Flight)
            }
            (Scene::Station(_) | Scene::Flight(_), _) => Err(Fault::Intake),
        }
    }

    #[must_use]
    pub const fn loading(&self) -> bool {
        matches!(self.departure.scene, DepartureScene::Loading { .. })
    }

    pub(in crate::production) fn advance(
        &mut self,
        content: &Content,
        rules: Rules,
        input: Input,
    ) -> Result<ProductionOutputs, Fault> {
        match input {
            Input::Loader(work) => self.load(content, work),
            Input::Scene(cut) => self.scene_cut(content, rules, &cut),
            Input::Shaft { .. } => Err(Fault::Timing),
        }
    }
}

impl Carry {
    fn flight_cut(
        &mut self,
        content: &data::assets::zebes::Zebes,
        flight: &mut zebes::State,
        frame: zebes::Frame,
    ) -> Result<zebes::Output, Fault> {
        let out = flight
            .advance(
                content,
                frame,
                self.progress.inventory.supplies.energy_capacity,
            )
            .map_err(Fault::Flight)?;
        if let Some(pages) = &out.pages {
            pages.install(&mut self.video.memory.vram);
        }
        if frame.cut.finished() {
            display::flight(&mut self.video, flight, &out);
        }
        Ok(out)
    }

    fn station_page(&mut self, page: &explosion::Pages) -> Result<(), Fault> {
        match page {
            explosion::Pages::Station {
                map,
                graphics,
                sprites,
            } => {
                crate::exact::art::station_pages(
                    &mut self.video.memory.vram,
                    map,
                    graphics,
                    sprites,
                )
                .ok_or(Fault::Drawing)?;
                self.landing
                    .pending_shadow()
                    .ok_or(Fault::Drawing)?
                    .bg2
                    .fill(0x002f);
            }
            explosion::Pages::Ship(region, map) => crate::exact::art::station_map(
                &mut self.video.memory.vram,
                index(Station(match region {
                    scenes::explosion::MapRegion::Upper => StationTarget::UpperMap,
                    scenes::explosion::MapRegion::Lower => StationTarget::LowerMap,
                })),
                map,
            )
            .ok_or(Fault::Drawing)?,
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
