mod display;
mod progress;
pub use progress::Remembered;
use serde::{Deserialize, Serialize};

use super::{explosion, landing_site, zebes};
use crate::production::{ProductionOutputs, scene_mode};
use crate::state::video::{Oam, VRAM_WORDS, Video};
use data::id::DoorwayId;
use screens_departure::{
    CarriedDestination, CutEnd, CutTaken, DepartureScene, DepartureState, EntryDoor,
    FlightDestination, FlightStart, InheritedRun, LoaderWork, RandomDraw, SceneReport,
    StationHandsOn, StationStage, take_cut,
};
use types::ceres_blackout::FinishedPasses;
use types::explosion::ExplosionStage;
use types::save_files::RunSnapshot;
use types::zebes::SubtitleChoice;
use types::{Parts, WholeEnergy};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub placement: landing_site::Placement,
    pub station: u16,
}

impl super::State {
    #[must_use]
    pub fn departure_progress(&self) -> Remembered {
        let mut progress = Remembered::from(&self.progress);
        progress.restore_energy(self.health.energy.whole.get());
        progress
    }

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
        let area = crate::production::room_loading::area(room.area).ok()?;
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
            room.area,
            landing_site::AreaMaps {
                active: landing_site::ExploredMap {
                    cells: super::save_snapshot::explored(&self.hud),
                    available: self.progress.maps[area].is_known(),
                },
                crateria: landing_site::ExploredMap {
                    cells: data::map::MapCells::from_bitmap(stored),
                    available: selected.progress.maps_collected[types::Area::Crateria],
                },
            },
        ))
    }
}

#[must_use]
pub fn entry_door(door: Option<DoorwayId>) -> EntryDoor {
    door.map_or(EntryDoor::NoDoor, |door| {
        EntryDoor::Entered(types::DoorwayId(door.0))
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    pub video: Video,
    pub room: Room,
    pub landing: landing_site::State,
    pub progress: Remembered,
    pub publication: crate::state::video::Registers,
    pub random: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub station: data::assets::explosion::Station,
    pub flight: data::assets::zebes::Zebes,
    pub landing: data::assets::landing_site::Graphics,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    #[serde(skip)]
    station_handed_on: bool,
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
            station_handed_on: false,
        }
    }

    pub(in crate::production) fn restore_station_handoff(&mut self) {
        self.station_handed_on = scene_mode::restored_station(&self.scene, self.departure.scene);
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
            Input::Scene(cut) => self.scene_cut(content, rules, cut),
            Input::Shaft { .. } => Err(Fault::Timing),
        }
    }

    fn load(
        &mut self,
        content: &Content,
        work: landing_site::Work,
    ) -> Result<ProductionOutputs, Fault> {
        let offered = match work {
            landing_site::Work::Open { .. } => LoaderWork::Open,
            landing_site::Work::Hold
            | landing_site::Work::Transfer { .. }
            | landing_site::Work::Drain => LoaderWork::Continue,
        };
        let mut departure = self.departure;
        let taken: Taken = take_cut(&mut departure, DepartureCut::Loader(offered));
        let (
            CutTaken::LoaderOpens(_) | CutTaken::LoaderContinues,
            DepartureScene::Loading { destination, .. },
        ) = (taken, departure.scene)
        else {
            return Err(Fault::Timing);
        };
        let mut sequence = types::RandomSequence {
            number: types::RandomNumber(self.carry.random),
        };
        let pending = matches!(self.carry.landing.phase(), landing_site::Phase::Pending);
        self.carry
            .landing
            .advance(
                destination,
                &mut sequence,
                &mut self.carry.video,
                &content.landing,
                work,
            )
            .map_err(Fault::Landing)?;
        if !pending {
            return Err(Fault::LandingSiteStart);
        }
        self.carry.random = sequence.number.0;
        self.departure = departure;
        Ok(ProductionOutputs::LandingSite)
    }

    fn scene_cut(
        &mut self,
        content: &Content,
        rules: Rules,
        cut: explosion::Cut,
    ) -> Result<ProductionOutputs, Fault> {
        let finished = matches!(cut, explosion::Cut::Finished { .. });
        let end = if finished {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        };
        let mut departure = self.departure;
        let (output, draw) = match &mut self.scene {
            Scene::Station(station) => {
                let report = scene_mode::station_work(station, self.station_handed_on, || {
                    station_stage(station.scene.stage)
                })?;
                let setup = report == SceneReport::Station(StationStage::Setup);
                match take_cut(&mut departure, DepartureCut::Scene(end, report)) {
                    CutTaken::Station(draw) => {
                        if setup {
                            display::opening(
                                &mut self.carry.video,
                                screens_zebes::FlightView::ShipAndSprites,
                            );
                        }
                        let out = self.carry.station_cut(content, rules, station, cut)?;
                        self.station_handed_on = scene_mode::station_handed_on(&out);
                        (ProductionOutputs::Explosion(Box::new(out)), draw)
                    }
                    CutTaken::FlightStarts(start, draw) => {
                        display::opening(
                            &mut self.carry.video,
                            screens_zebes::FlightView::MosaicPage,
                        );
                        let mut flight = flight(start);
                        flight.validate(&content.flight).map_err(Fault::Flight)?;
                        let out = self
                            .carry
                            .flight_cut(content, rules, &mut flight, finished)?;
                        if out.scene.requests.handoff.is_some() {
                            return Err(Fault::Timing);
                        }
                        self.scene = Scene::Flight(Box::new(flight));
                        self.station_handed_on = false;
                        (ProductionOutputs::Zebes(Box::new(out)), draw)
                    }
                    CutTaken::Flight(_)
                    | CutTaken::LoaderOpens(_)
                    | CutTaken::LoaderContinues
                    | CutTaken::Refused => return Err(Fault::Timing),
                }
            }
            Scene::Flight(flight) => {
                let out = self.carry.flight_cut(content, rules, flight, finished)?;
                let ask = scene_mode::load_ask(out.scene.requests.handoff.is_some());
                let report = SceneReport::Flight(ask);
                let CutTaken::Flight(draw) =
                    take_cut(&mut departure, DepartureCut::Scene(end, report))
                else {
                    return Err(Fault::Timing);
                };
                (ProductionOutputs::Zebes(Box::new(out)), draw)
            }
        };
        if draw == RandomDraw::Drawn {
            self.carry.draw();
        }
        self.departure = departure;
        if finished {
            self.carry.publication = self.carry.video.committed;
        }
        Ok(output)
    }
}

type DepartureCut = screens_departure::Cut<samus_health::State, Oam>;
type Taken = CutTaken<samus_health::State, Oam>;

const fn station_stage(stage: ExplosionStage) -> Result<StationStage, Fault> {
    Ok(match stage {
        ExplosionStage::Complete => return Err(Fault::Timing),
        ExplosionStage::Pending(dark) if dark.one_fewer().is_some() => StationStage::Dark,
        ExplosionStage::Pending(_) => StationStage::Setup,
        ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Holding(_)
        | ExplosionStage::Dimming => StationStage::Running,
    })
}

pub(in crate::production) fn hands_on(
    station: &explosion::State,
) -> Result<StationHandsOn<samus_health::State, Oam>, Fault> {
    let refused = Fault::Station(explosion::Fault::State);
    Ok(StationHandsOn {
        run: InheritedRun {
            finished: FinishedPasses(station.finished),
            health: station.health,
            capacity: WholeEnergy::new(station.maximum).ok_or(refused)?,
            subtitles: if station.japanese_subtitles {
                SubtitleChoice::WithJapanese
            } else {
                SubtitleChoice::EnglishOnly
            },
            palette: Box::new(station.colours.palette.clone()),
            sprites: station.oam,
            places: station.colours.effects.clone(),
        },
        destination: match station.destination {
            explosion::Destination::LandingSite => FlightDestination::LandingSite,
            explosion::Destination::CeresStart => FlightDestination::BackToCeres,
        },
    })
}

fn flight(start: FlightStart<samus_health::State, Oam>) -> zebes::State {
    let FlightStart { run, destination } = start;
    zebes::State::start(
        run.finished.0,
        run.health,
        run.capacity,
        zebes::Colours {
            palette: *run.palette,
            effects: run.places,
        },
        run.sprites,
        run.subtitles,
        match destination {
            CarriedDestination::LandingSite => zebes::LoadDestination::LandingSite,
        },
    )
}

impl Carry {
    fn station_cut(
        &mut self,
        content: &Content,
        rules: Rules,
        station: &mut explosion::State,
        cut: explosion::Cut,
    ) -> Result<explosion::Output, Fault> {
        let out = station
            .advance(&content.station, rules.station, cut)
            .map_err(Fault::Station)?;
        for page in &out.pages {
            self.station_page(page)?;
        }
        if matches!(cut, explosion::Cut::Finished { .. }) {
            display::station(&mut self.video, station, &out);
        }
        Ok(out)
    }

    fn flight_cut(
        &mut self,
        content: &Content,
        rules: Rules,
        flight: &mut zebes::State,
        finished: bool,
    ) -> Result<zebes::Output, Fault> {
        let advance = if finished {
            zebes::Cut::Finished
        } else {
            zebes::Cut::BorrowedLag
        };
        let out = flight
            .advance(&content.flight, rules.flight, advance)
            .map_err(Fault::Flight)?;
        if let Some(pages) = &out.pages {
            pages.install(&mut self.video.memory.vram);
        }
        if out.scene.requests.handoff.is_some() {
            self.progress
                .restore_energy(flight.health.energy.whole.get());
        }
        if finished {
            display::flight(&mut self.video, flight, &out);
        }
        Ok(out)
    }

    fn draw(&mut self) {
        let mut sequence = types::RandomSequence {
            number: types::RandomNumber(self.random),
        };
        self.random = game_random::advance_random(&mut sequence).0;
    }

    fn station_page(&mut self, page: &explosion::Pages) -> Result<(), Fault> {
        match page {
            explosion::Pages::Station {
                map,
                graphics,
                sprites,
            } => {
                let words = self
                    .video
                    .memory
                    .vram
                    .get_mut(..map.len())
                    .ok_or(Fault::Drawing)?;
                if words.len() != graphics.len() || !sprites.len().is_multiple_of(2) {
                    return Err(Fault::Drawing);
                }
                for ((word, &map), &tile) in words.iter_mut().zip(map).zip(graphics) {
                    *word = u16::from_le_bytes([map, tile]);
                }
                let words = self
                    .video
                    .memory
                    .vram
                    .get_mut(0x6000..)
                    .ok_or(Fault::Drawing)?;
                if words.len() != sprites.len() / 2 {
                    return Err(Fault::Drawing);
                }
                for (word, &pair) in words.iter_mut().zip(sprites.as_chunks::<2>().0) {
                    *word = u16::from_le_bytes(pair);
                }
                self.landing
                    .pending_shadow()
                    .ok_or(Fault::Drawing)?
                    .bg2
                    .fill(0x002f);
            }
            explosion::Pages::Ship(region, map) => self.low_map(
                match region {
                    screens_explosion::MapRegion::Upper => 0,
                    screens_explosion::MapRegion::Lower => 0x300,
                },
                map,
            )?,
        }
        Ok(())
    }

    fn low_map(&mut self, start: usize, map: &[u8]) -> Result<(), Fault> {
        let words = self
            .video
            .memory
            .vram
            .get_mut(start..start.saturating_add(map.len()))
            .ok_or(Fault::Drawing)?;
        for (word, &cell) in words.iter_mut().zip(map) {
            *word = (*word & 0xff00) | u16::from(cell);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
