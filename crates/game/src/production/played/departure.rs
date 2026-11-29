//! Dispatch the flight from the station's blackout, carrying the running game's state.

mod display;
mod progress;
pub use progress::Remembered;

use super::{explosion, landing_site, zebes};
use crate::production::ProductionOutputs;
use crate::state::video::{Oam, VRAM_WORDS, Video};
use canonical::Canonical;
use canonical::model::{Model, Pinned};
use data::id::DoorwayId;
use screens_departure::{
    CarriedDestination, CutEnd, CutTaken, DepartureScene, DepartureState, EntryDoor,
    FlightDestination, FlightStart, InheritedRun, LoadAsk, LoaderWork, RandomDraw, SceneReport,
    StationHandsOn, StationStage, take_cut,
};
use types::ceres_blackout::FinishedPasses;
use types::explosion::ExplosionStage;
use types::save_files::RunSnapshot;
use types::zebes::SubtitleChoice;
use types::{Parts, WholeEnergy};

/// The departure model's State in the engine's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeparturePin;

impl Pinned for DeparturePin {
    type State = DepartureState;
    const NAME: &'static str = "production-screens-departure";
    const SHAPE: u64 = 0xBE55_C76A_7C71_C117;
}

/// The shaft placement and map owners retained during the cinematics.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// The shaft's current room, camera and Samus placement.
    pub placement: landing_site::Placement,
    /// Station selected at the elevator origin, before the loader opens its destination.
    pub station: u16,
}

impl super::State {
    /// Carry persistent progress with the whole energy reached by gameplay Health.
    #[must_use]
    pub fn departure_progress(&self) -> Remembered {
        let mut progress = Remembered::from(&self.progress);
        progress.restore_energy(self.health.0.energy.whole.get());
        progress
    }

    /// Capture the current room, the door she entered it through and the exploration still
    /// needed by the next scene.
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
        let camera = self.camera.0.position();
        let samus = self.samus.movement.0.position;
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
                    cells: super::save_snapshot::explored(&self.hud.0),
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

/// The door she entered the room she left through, as the departure keeps it.
#[must_use]
pub fn entry_door(door: Option<DoorwayId>) -> EntryDoor {
    door.map_or(EntryDoor::NoDoor, |door| {
        EntryDoor::Entered(types::DoorwayId(door.0))
    })
}

/// The continuing game owners outside the selected cinematic.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Carry {
    /// Physical display memory and committed registers.
    pub video: Video,
    /// The shaft and saved map.
    pub room: Room,
    /// Retained maps and shadow tilemaps, then the unfinished receiving loader.
    pub landing: landing_site::State,
    /// Persistent inventory, map status and events, including whole energy.
    pub progress: Remembered,
    /// Most recent finished display publication before an unfinished loader cut.
    pub publication: crate::state::video::Registers,
    /// Current game-random sequence value, retained across both scenes.
    pub random: u16,
}

/// Static assets reached after the station publishes its blackout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    /// Station artwork and the cinematic before the flight.
    pub station: data::assets::explosion::Station,
    /// The flight and the artwork installed by its setup.
    pub flight: data::assets::zebes::Zebes,
    /// Standard gameplay graphics at the start of the room load.
    pub landing: data::assets::landing_site::Graphics,
}

/// Selected rule settings for both cinematic owners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Station reveal, breakup and departure rules, and its colour effects'.
    pub station: explosion::Rules,
    /// Flight, caption and departure rules.
    pub flight: zebes::Rules,
}

impl Rules {
    /// The original game's settings.
    pub const REFERENCE: Self = Self {
        station: explosion::Rules::REFERENCE,
        flight: zebes::Rules::REFERENCE,
    };
}

/// A scheduler opportunity or a direct DMA receipt from the platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A shaft opportunity and the station's scheduler if the elevator dispatches this cut.
    Shaft {
        /// Shaft work and requested publication.
        work: crate::production::blackout::Cut,
        /// The receiving opportunity for the station.
        station: explosion::Cut,
    },
    /// Borrowed work completion and post-service music occupancy.
    Scene(explosion::Cut),
    /// Progress of an unfinished receiving loader.
    Loader(landing_site::Work),
}

/// The station or flight whose complete state is carried through the blackout.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub enum Scene {
    /// The station and its scheduler, including a pending dispatch of the flight.
    Station(Box<explosion::State>),
    /// The flight and its scheduler, including the pending Landing Site destination.
    Flight(Box<zebes::State>),
}

/// The complete continuation from an elevator blackout to the first room load.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The running or last completed cinematic.
    pub scene: Scene,
    /// The departure model's State: which part takes the cuts, the entry door and the
    /// destination.
    pub departure: Model<DeparturePin>,
    /// The shared owners and unfinished loader.
    pub carry: Carry,
}

/// A missing producer, invalid origin or unavailable drawing transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// One of the carried memories does not have its admitted size.
    Intake,
    /// The station declined its state or inputs.
    Station(explosion::Fault),
    /// The flight declined its state or inputs.
    Flight(zebes::Fault),
    /// A drawing transfer extends outside the receiving page.
    Drawing,
    /// Work or a transfer source is unavailable to the room loader.
    Landing(landing_site::Fault),
    /// The departure refused the cut: it belongs to no part now (Spec: screens-departure
    /// `SceneTakesTheCut`).
    Timing,
    /// Health's start of play at the Landing Site (samus-health `PlayStarts`) is due once the
    /// load has begun, at a moment within the load that no spec states: the record holds the
    /// warning on at the cut the load begins and off at the next.
    LandingSiteStart,
}

impl Run {
    pub(in crate::production) fn validate(&self, content: &Content) -> Result<(), Fault> {
        if self.carry.video.memory.vram.len() != VRAM_WORDS || !self.carry.landing.holds_maps() {
            return Err(Fault::Intake);
        }
        match (&self.scene, self.departure.0.scene) {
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

    /// The flight has asked for the Landing Site load.
    #[must_use]
    pub const fn loading(&self) -> bool {
        matches!(self.departure.0.scene, DepartureScene::Loading { .. })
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

    /// Spec: screens-departure `SceneTakesTheCut`. A loader's cut goes to the load once the
    /// model accepts it.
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
        let mut departure = self.departure.0;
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
        self.departure.0 = departure;
        Ok(ProductionOutputs::LandingSite)
    }

    /// Spec: screens-departure `SceneTakesTheCut`, `CinematicRandomDraws`. The station or the
    /// flight takes a scene cut as the model says, and the random sequence advances when it
    /// draws.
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
        let mut departure = self.departure.0;
        let (output, draw) = match &mut self.scene {
            Scene::Station(station) => {
                let report = match station.scene.0.stage {
                    ExplosionStage::Complete => SceneReport::HandedOff(hands_on(station)?),
                    ExplosionStage::Pending(dark) if dark.one_fewer().is_some() => {
                        SceneReport::Station(StationStage::Dark)
                    }
                    ExplosionStage::Pending(_) => SceneReport::Station(StationStage::Setup),
                    ExplosionStage::WaitingForMusic
                    | ExplosionStage::Revealing
                    | ExplosionStage::Station
                    | ExplosionStage::Departing
                    | ExplosionStage::Holding(_)
                    | ExplosionStage::Dimming => SceneReport::Station(StationStage::Running),
                };
                let setup = report == SceneReport::Station(StationStage::Setup);
                match take_cut(&mut departure, DepartureCut::Scene(end, report)) {
                    CutTaken::Station(draw) => {
                        if setup {
                            display::opening(
                                &mut self.carry.video,
                                types::zebes::FlightView::ShipAndSprites,
                            );
                        }
                        (self.carry.station_cut(content, rules, station, cut)?, draw)
                    }
                    CutTaken::FlightStarts(start, draw) => {
                        display::opening(
                            &mut self.carry.video,
                            types::zebes::FlightView::MosaicPage,
                        );
                        let mut flight = flight(start);
                        flight.validate(&content.flight).map_err(Fault::Flight)?;
                        let out = self
                            .carry
                            .flight_cut(content, rules, &mut flight, finished)?;
                        // The model starts the flight without reading a load request, so one on
                        // its first cut belongs to no rule.
                        if out.scene.requests.handoff.is_some() {
                            return Err(Fault::Timing);
                        }
                        self.scene = Scene::Flight(Box::new(flight));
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
                let ask = if out.scene.requests.handoff.is_some() {
                    LoadAsk::Asked
                } else {
                    LoadAsk::NotAsked
                };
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
        self.departure.0 = departure;
        if finished {
            self.carry.publication = self.carry.video.committed;
        }
        Ok(output)
    }
}

/// The scene cuts' Health and sprites, as the station hands them on to the flight.
type DepartureCut = screens_departure::Cut<samus_health::State, Oam>;
type Taken = CutTaken<samus_health::State, Oam>;

/// What the handed-off station hands on to the flight (Spec: screens-departure
/// `SceneTakesTheCut`).
fn hands_on(station: &explosion::State) -> Result<StationHandsOn<samus_health::State, Oam>, Fault> {
    let refused = Fault::Station(explosion::Fault::State);
    Ok(StationHandsOn {
        run: InheritedRun {
            finished: FinishedPasses(station.finished),
            health: station.health.0,
            capacity: WholeEnergy::new(station.maximum).ok_or(refused)?,
            subtitles: if station.japanese_subtitles {
                SubtitleChoice::WithJapanese
            } else {
                SubtitleChoice::EnglishOnly
            },
            palette: Box::new(station.colours.0.palette.clone()),
            sprites: station.oam,
            places: station.colours.0.effects.clone(),
        },
        destination: match station.destination {
            explosion::Destination::LandingSite => FlightDestination::LandingSite,
            explosion::Destination::CeresStart => FlightDestination::BackToCeres,
        },
    })
}

/// The flight, started with what the station handed on.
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
    ) -> Result<ProductionOutputs, Fault> {
        let out = station
            .advance(&content.station, rules.station, cut)
            .map_err(Fault::Station)?;
        for page in &out.pages {
            self.station_page(page)?;
        }
        if matches!(cut, explosion::Cut::Finished { .. }) {
            display::station(&mut self.video, station, &out);
        }
        Ok(ProductionOutputs::Explosion(Box::new(out)))
    }

    fn flight_cut(
        &mut self,
        content: &Content,
        rules: Rules,
        flight: &mut zebes::State,
        finished: bool,
    ) -> Result<zebes::Output, Fault> {
        let advance = if finished {
            screens_zebes::FrameAdvance::Finished
        } else {
            screens_zebes::FrameAdvance::BorrowedLag
        };
        let out = flight
            .advance(&content.flight, rules.flight, advance)
            .map_err(Fault::Flight)?;
        if let Some(pages) = &out.pages {
            pages.install(&mut self.video.memory.vram);
        }
        if out.scene.requests.handoff.is_some() {
            self.progress
                .restore_energy(flight.health.0.energy.whole.get());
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
