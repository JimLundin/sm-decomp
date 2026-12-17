use crate::exact::vram_map::{StationTarget, VideoLayout::Station, index};
mod display;
use serde::{Deserialize, Serialize};

use super::{explosion, landing_site, zebes};
use crate::production::{ProductionOutputs, scene_mode};
use crate::state::video::{Oam, VRAM_WORDS, Video};
use ::save_files::RunSnapshot;
use scenes::blackout::FinishedPasses;
use scenes::departure::{
    CutEnd, CutTaken, DepartureScene, DepartureState, EntryDoor, FlightStart, InheritedRun,
    LoaderWork, RandomDraw, SceneReport, StationHandsOn, StationStage, take_cut,
};
use scenes::explosion::state::ExplosionStage;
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

#[must_use]
pub const fn entry_door(door: Option<DoorwayId>) -> EntryDoor {
    match door {
        Some(door) => EntryDoor::Entered(door),
        None => EntryDoor::NoDoor,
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
    pub departure: DepartureState,
    pub carry: Carry,
    #[serde(skip)]
    station_handed_on: StationHandoff,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StationHandoff {
    #[default]
    Waiting,
    HandedOn,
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
            station_handed_on: StationHandoff::Waiting,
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
            Input::Scene(cut) => self.scene_cut(content, rules, &cut),
            Input::Shaft { .. } => Err(Fault::Timing),
        }
    }

    fn load(
        &mut self,
        content: &Content,
        work: landing_site::Work,
    ) -> Result<ProductionOutputs, Fault> {
        let offered = match work {
            landing_site::Work::Open(_) => LoaderWork::Open,
            landing_site::Work::Hold
            | landing_site::Work::Transfer(_)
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
        let mut sequence = shared_random::RandomSequence {
            number: shared_random::RandomNumber(self.carry.random),
        };
        let pending = matches!(self.carry.landing.phase(), landing_site::Phase::Pending);
        self.carry
            .landing
            .advance(
                destination,
                landing_site::Loader {
                    random: &mut sequence,
                    video: &mut self.carry.video,
                    content: &content.landing,
                },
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
        cut: &explosion::Cut,
    ) -> Result<ProductionOutputs, Fault> {
        let end = match cut {
            explosion::Cut::Finished { .. } => CutEnd::Finished,
            explosion::Cut::Unfinished { .. } => CutEnd::Unfinished,
        };
        let mut departure = self.departure;
        let frame = zebes::Frame {
            rules: rules.flight,
            cut: match end {
                CutEnd::Finished => zebes::Cut::Finished,
                CutEnd::Unfinished => zebes::Cut::BorrowedLag,
            },
        };
        let (output, draw) = match &mut self.scene {
            Scene::Station(station) => {
                let report = station_report(station, self.station_handed_on)?;
                let opening = station_opening(&report);
                let taken = take_cut(&mut departure, DepartureCut::Scene(end, report));
                self.station_taken(
                    content,
                    rules.station,
                    StationCut {
                        taken,
                        cut,
                        opening,
                        flight_frame: frame,
                    },
                )?
            }
            Scene::Flight(flight) => {
                let out = self.carry.flight_cut(&content.flight, flight, frame)?;
                let draw = flight_taken(&mut departure, end, &out)?;
                (ProductionOutputs::Zebes(Box::new(out)), draw)
            }
        };
        if draw == RandomDraw::Drawn {
            self.carry.draw();
        }
        self.departure = departure;
        if end == CutEnd::Finished {
            self.carry.publication = self.carry.video.committed;
        }
        Ok(output)
    }

    fn station_taken(
        &mut self,
        content: &Content,
        rules: explosion::Rules,
        frame: StationCut<'_>,
    ) -> Result<(ProductionOutputs, RandomDraw), Fault> {
        let Scene::Station(station) = &mut self.scene else {
            return Err(Fault::Timing);
        };
        match frame.taken {
            CutTaken::Station(draw) => {
                open_view(&mut self.carry.video, frame.opening);
                let out = station
                    .advance(&content.station, rules, frame.cut)
                    .map_err(Fault::Station)?;
                self.carry.publish_station(station, &out, frame.cut)?;
                self.station_handed_on = scene_mode::station_handed_on(&out);
                Ok((ProductionOutputs::Explosion(Box::new(out)), draw))
            }
            CutTaken::FlightStarts(start, draw) => {
                let (flight, out) =
                    self.carry
                        .start_flight(&content.flight, start, frame.flight_frame)?;
                self.scene = Scene::Flight(Box::new(flight));
                self.station_handed_on = StationHandoff::Waiting;
                Ok((ProductionOutputs::Zebes(Box::new(out)), draw))
            }
            CutTaken::Flight(_)
            | CutTaken::LoaderOpens(_)
            | CutTaken::LoaderContinues
            | CutTaken::Refused => Err(Fault::Timing),
        }
    }
}

type DepartureCut = scenes::departure::DepartureCut<player::health::State, Oam>;
type Taken = CutTaken<player::health::State, Oam>;

struct StationCut<'a> {
    taken: Taken,
    cut: &'a explosion::Cut,
    opening: Option<scenes::zebes::ZebesView>,
    flight_frame: zebes::Frame,
}

fn station_report(
    station: &explosion::State,
    handoff: StationHandoff,
) -> Result<SceneReport<player::health::State, Oam>, Fault> {
    scene_mode::station_work(station, handoff, || station_stage(station.scene.stage))
}

const fn station_opening(
    report: &SceneReport<player::health::State, Oam>,
) -> Option<scenes::zebes::ZebesView> {
    if matches!(report, SceneReport::Station(StationStage::Setup)) {
        Some(scenes::zebes::ZebesView::ShipAndSprites)
    } else {
        None
    }
}

fn open_view(video: &mut Video, opening: Option<scenes::zebes::ZebesView>) {
    if let Some(view) = opening {
        display::opening(video, view);
    }
}

fn flight_taken(
    departure: &mut DepartureState,
    end: CutEnd,
    out: &zebes::Output,
) -> Result<RandomDraw, Fault> {
    let ask = scene_mode::load_ask(out.scene.requests.handoff);
    let report = SceneReport::Flight(ask);
    let CutTaken::Flight(draw) = take_cut(departure, DepartureCut::Scene(end, report)) else {
        return Err(Fault::Timing);
    };
    Ok(draw)
}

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
) -> StationHandsOn<player::health::State, Oam> {
    StationHandsOn {
        run: InheritedRun {
            finished: FinishedPasses(station.finished),
            health: station.health,
            subtitles: station.japanese_subtitles.0,
            palette: Box::new(station.colours.palette.clone()),
            sprites: station.oam,
            places: station.colours.effects.clone(),
        },
        destination: station.destination,
    }
}

fn flight(start: FlightStart<player::health::State, Oam>) -> zebes::State {
    let FlightStart { run, destination } = start;
    zebes::State::start(
        zebes::SceneSeed {
            finished: run.finished.0,
            health: run.health,
            colours: zebes::Colours {
                palette: *run.palette,
                effects: run.places,
            },
            oam: run.sprites,
            subtitles: run.subtitles,
        },
        destination,
    )
}

impl Carry {
    fn publish_station(
        &mut self,
        station: &explosion::State,
        out: &explosion::Output,
        cut: &explosion::Cut,
    ) -> Result<(), Fault> {
        for page in &out.pages {
            self.station_page(page)?;
        }
        if matches!(cut, explosion::Cut::Finished { .. }) {
            display::station(&mut self.video, station, out);
        }
        Ok(())
    }

    fn start_flight(
        &mut self,
        content: &data::assets::zebes::Zebes,
        start: FlightStart<player::health::State, Oam>,
        frame: zebes::Frame,
    ) -> Result<(zebes::State, zebes::Output), Fault> {
        display::opening(&mut self.video, scenes::zebes::ZebesView::MosaicPage);
        let mut flight = flight(start);
        flight.validate(content).map_err(Fault::Flight)?;
        let out = self.flight_cut(content, &mut flight, frame)?;
        if out.scene.requests.handoff.is_some() {
            return Err(Fault::Timing);
        }
        Ok((flight, out))
    }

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

    fn draw(&mut self) {
        let mut sequence = shared_random::RandomSequence {
            number: shared_random::RandomNumber(self.random),
        };
        self.random = shared_random::advance_random(&mut sequence).0;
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
