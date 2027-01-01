use crate::exact::encode::tiles;
pub(super) mod display;
mod frame;
use serde::{Deserialize, Serialize};
use session::progress::Progress;

use super::{explosion, landing_site, zebes};
use crate::production::escape_departure::Output;
use crate::state::video::Video;
use ::save_files::RunSnapshot;
use flow::modes::{DepartureScene, DepartureState};
use rooms::landing_load::MapAvailability;
use types::Parts;
use types::{DoorwayId, StationId};

#[derive(Clone, Copy)]
pub struct Scope<'a> {
    pub progress: &'a Progress,
    pub content: &'a Content,
    pub rules: Rules,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepartureRoom {
    pub room: Room,
    pub entered_through: Option<DoorwayId>,
    pub area: landing_site::Area,
    pub maps: landing_site::AreaMaps,
}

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
        progress: &Progress,
    ) -> Option<DepartureRoom> {
        let room = &self.passage.room;
        let area = room.area;
        let stored = selected.maps[types::Area::Crateria]
            .as_slice()
            .try_into()
            .ok()?;
        Some(DepartureRoom {
            room: self.departure_placement(),
            entered_through: room.entered_through,
            area: landing_site::Area::from(room.area),
            maps: landing_site::AreaMaps {
                active: landing_site::ExploredMap {
                    cells: super::save_snapshot::explored(&self.hud),
                    available: MapAvailability::of(progress.maps[area]),
                },
                crateria: landing_site::ExploredMap {
                    cells: data::map::MapCells::from_bitmap(stored),
                    available: MapAvailability::collected(
                        &selected.progress.maps_collected,
                        types::Area::Crateria,
                    ),
                },
            },
        })
    }

    fn departure_placement(&self) -> Room {
        let pixels = |position: types::Position| {
            [position.x.pixel(), position.y.pixel()].map(|core::num::Wrapping(pixel)| pixel)
        };
        let StationId(station) = self.passage.station;
        Room {
            placement: landing_site::Placement {
                room: self.passage.room.id,
                camera: pixels(self.camera.position()),
                samus: pixels(self.samus.movement.position),
            },
            station,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    pub room: Room,
    pub landing: landing_site::State,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub station: data::assets::explosion::Station,
    pub flight: data::assets::zebes::Zebes,
    pub landing: data::assets::landing_site::Graphics,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub station: scenes::hold::Rules,
    pub flight: scenes::hold::Rules,
    pub effects: effects::palette::Rules,
    pub sprites: render::budget::Rules,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinematicRules {
    pub scene: scenes::hold::Rules,
    pub effects: effects::palette::Rules,
    pub sprites: render::budget::Rules,
}

impl Rules {
    #[must_use]
    pub const fn with_sprites(self, sprites: render::budget::Rules) -> Self {
        Self { sprites, ..self }
    }

    pub const REFERENCE: Self = Self {
        station: scenes::hold::Rules::SPACE_REFERENCE,
        flight: scenes::hold::Rules::PLANET_REFERENCE,
        effects: effects::palette::Rules::REFERENCE,
        sprites: render::budget::Rules::REFERENCE,
    };

    pub(super) const fn station(self) -> CinematicRules {
        self.cinematic(self.station)
    }

    #[must_use]
    pub const fn flight(self) -> CinematicRules {
        self.cinematic(self.flight)
    }

    const fn cinematic(self, scene: scenes::hold::Rules) -> CinematicRules {
        CinematicRules {
            scene,
            effects: self.effects,
            sprites: self.sprites,
        }
    }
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

    pub(in crate::production) fn validate(
        &self,
        video: Option<&Video>,
        content: &Content,
        rules: Rules,
    ) -> Result<(), Fault> {
        rules.check_sprites(video)?;
        if self.carry.landing.has_maps() {
            self.validate_scene(content, rules)
        } else {
            Err(Fault::Intake)
        }
    }

    fn validate_scene(&self, content: &Content, rules: Rules) -> Result<(), Fault> {
        match (&self.scene, self.departure.scene) {
            (Scene::Station(state), DepartureScene::Station(_)) => {
                state
                    .validate(&content.station, rules.station())
                    .map_err(Fault::Station)?;
                frame::check_station(state, content, rules)
            }
            (Scene::Flight(state), DepartureScene::Flight(_) | DepartureScene::Loading { .. }) => {
                self.validate_flight(state, content, rules)
            }
            (Scene::Station(_) | Scene::Flight(_), _) => Err(Fault::Intake),
        }
    }

    fn validate_flight(
        &self,
        state: &zebes::State,
        content: &Content,
        rules: Rules,
    ) -> Result<(), Fault> {
        if matches!(state.flow, zebes::Flow::Loading(_)) == self.is_loading() {
            state
                .validate(&content.flight, rules.flight())
                .map_err(Fault::Flight)
        } else {
            Err(Fault::Intake)
        }
    }

    #[must_use]
    pub const fn is_loading(&self) -> bool {
        matches!(self.departure.scene, DepartureScene::Loading { .. })
    }

    pub(in crate::production) fn advance(
        &mut self,
        screen: super::frame::Screen<'_>,
        scope: Scope<'_>,
        input: Input,
    ) -> Result<Output, Fault> {
        match input {
            Input::Loader(work) => self.load(screen, scope.content, work),
            Input::Scene(cut) => self.scene_cut(screen, scope, &cut),
            Input::Shaft { .. } => Err(Fault::Timing),
        }
    }
}

impl Carry {
    fn station_page(&mut self, video: &mut Video, page: &explosion::Pages) -> Result<(), Fault> {
        match page {
            explosion::Pages::Station {
                map,
                graphics,
                sprites,
            } => {
                tiles::station_pages(video, map, graphics, sprites).map_err(|_| Fault::Drawing)?;
                self.landing
                    .pending_shadow()
                    .ok_or(Fault::Drawing)?
                    .bg2
                    .fill(0x002f);
            }
            explosion::Pages::Ship(region, map) => {
                tiles::station_drawing(video, *region, map).map_err(|_| Fault::Drawing)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
