//! Dispatch the flight from the station's blackout, carrying the running game's state.

mod display;
mod progress;
pub use progress::Remembered;

use super::{explosion, landing_site, zebes};
use crate::production::ProductionOutputs;
use crate::state::video::{VRAM_WORDS, Video};
use canonical::Canonical;
use types::Parts;
use types::explosion::{DarkFrames, ExplosionStage};
use types::save_files::RunSnapshot;
use types::zebes::SubtitleChoice;

/// The shaft placement and map owners retained during the cinematics.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct Room {
    /// The shaft's current room, doorway, camera and Samus placement.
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

    /// Capture the current room and exploration still needed by the next scene.
    #[must_use]
    pub fn departure_room(
        &self,
        selected: &RunSnapshot,
    ) -> Option<(Room, landing_site::Area, landing_site::AreaMaps)> {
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
                    door: room.entered_through,
                    camera: [camera.x.pixel().0, camera.y.pixel().0],
                    samus: [samus.x.pixel().0, samus.y.pixel().0],
                },
                station: self.passage.station.0,
            },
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
    /// A new frame of work can open on the next cut.
    pub work_ready: bool,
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
    /// Work belongs to another scheduler phase.
    Timing,
}

impl Run {
    pub(in crate::production) fn validate(&self, content: &Content) -> Result<(), Fault> {
        if self.carry.video.memory.vram.len() != VRAM_WORDS || !self.carry.landing.holds_maps() {
            return Err(Fault::Intake);
        }
        match &self.scene {
            Scene::Station(state) => state.validate(&content.station).map_err(Fault::Station),
            Scene::Flight(state) => state.validate(&content.flight).map_err(Fault::Flight),
        }
    }

    /// The scheduler has dispatched the loader.
    #[must_use]
    pub fn loading(&self) -> bool {
        matches!(&self.scene, Scene::Flight(flight) if matches!(flight.flow,zebes::Flow::Loading(_)))
    }

    pub(in crate::production) fn advance(
        &mut self,
        content: &Content,
        rules: Rules,
        input: Input,
    ) -> Result<ProductionOutputs, Fault> {
        if let Input::Loader(work) = input {
            if !self.loading()
                || matches!(work, landing_site::Work::Open { .. }) && !self.carry.work_ready
            {
                return Err(Fault::Timing);
            }
            let Scene::Flight(flight) = &self.scene else {
                return Err(Fault::Timing);
            };
            let mut sequence = types::RandomSequence {
                number: types::RandomNumber(self.carry.random),
            };
            self.carry
                .landing
                .advance(
                    flight.flow,
                    &mut sequence,
                    &mut self.carry.video,
                    &content.landing,
                    work,
                )
                .map_err(Fault::Landing)?;
            self.carry.random = sequence.number.0;
            self.carry.work_ready = false;
            return Ok(ProductionOutputs::LandingSite);
        }
        let Input::Scene(cut) = input else {
            return Err(Fault::Timing);
        };
        let finished = matches!(cut, explosion::Cut::Finished { .. });
        if let Scene::Station(station) = &self.scene
            && station.scene.0.stage == ExplosionStage::Complete
        {
            display::opening(&mut self.carry.video, types::zebes::FlightView::MosaicPage);
            let flight = from_station(station);
            flight.validate(&content.flight).map_err(Fault::Flight)?;
            self.scene = Scene::Flight(Box::new(flight));
        }

        let output = match &mut self.scene {
            Scene::Station(station) => {
                let preparing = matches!(
                    station.scene.0.stage,
                    ExplosionStage::Pending(dark) if dark.one_fewer().is_none()
                );
                if draws_random(station.scene.0.stage, self.carry.work_ready, finished) {
                    self.carry.draw();
                }
                if preparing {
                    self.carry.room.placement.door = None;
                    display::opening(
                        &mut self.carry.video,
                        types::zebes::FlightView::ShipAndSprites,
                    );
                }
                let out = station
                    .advance(&content.station, rules.station, cut)
                    .map_err(Fault::Station)?;
                for page in &out.pages {
                    self.carry.station_page(page)?;
                }
                if finished {
                    display::station(&mut self.carry.video, station, &out);
                }
                ProductionOutputs::Explosion(Box::new(out))
            }
            Scene::Flight(flight) => {
                if self.carry.work_ready {
                    self.carry.draw();
                }
                let advance = if finished {
                    screens_zebes::FrameAdvance::Finished
                } else {
                    screens_zebes::FrameAdvance::BorrowedLag
                };
                let out = flight
                    .advance(&content.flight, rules.flight, advance)
                    .map_err(Fault::Flight)?;
                if let Some(pages) = &out.pages {
                    pages.install(&mut self.carry.video.memory.vram);
                }
                if out.scene.requests.handoff.is_some() {
                    self.carry
                        .progress
                        .restore_energy(flight.health.0.energy.whole.get());
                }
                if finished {
                    display::flight(&mut self.carry.video, flight, &out);
                }
                ProductionOutputs::Zebes(Box::new(out))
            }
        };
        self.carry.work_ready = finished;
        if finished {
            self.carry.publication = self.carry.video.committed;
        }
        Ok(output)
    }
}

/// Whether the station's cut draws a random number: on its first dark frame when work was
/// ready, and on each finished cut from the setup through the scene's last.
const fn draws_random(stage: ExplosionStage, work_ready: bool, finished: bool) -> bool {
    match stage {
        ExplosionStage::Pending(DarkFrames::OPENING) => work_ready,
        ExplosionStage::Pending(dark) => dark.one_fewer().is_none() && finished,
        ExplosionStage::Complete => false,
        ExplosionStage::Dimming
        | ExplosionStage::Holding(_)
        | ExplosionStage::Departing
        | ExplosionStage::Station
        | ExplosionStage::Revealing
        | ExplosionStage::WaitingForMusic => finished,
    }
}

fn from_station(station: &explosion::State) -> zebes::State {
    zebes::State::start(
        station.finished,
        station.health.0,
        station.maximum,
        zebes::Colours {
            palette: station.palette,
            effects: station.effects.0.clone(),
        },
        station.oam,
        if station.japanese_subtitles {
            SubtitleChoice::WithJapanese
        } else {
            SubtitleChoice::EnglishOnly
        },
        match station.destination {
            explosion::Destination::LandingSite => zebes::LoadDestination::LandingSite,
            explosion::Destination::CeresStart => zebes::LoadDestination::CeresStart,
        },
    )
}

impl Carry {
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
mod tests {
    use super::Remembered;
    use core::num::Wrapping;
    use run_progress::Supply;
    use samus_health::WholeEnergy;

    #[test]
    fn handoff_keeps_live_energy_and_the_rest_of_progress() {
        let mut room = super::super::tests::state(Vec::new());
        room.health.0.energy.whole = WholeEnergy::new(61).unwrap();
        room.health.0.energy.fraction = 0x8000;
        room.progress.inventory.held.0[Supply::Missiles] = Wrapping(3);
        room.progress.opened.0.insert(types::DoorId(1));

        let mut expected = room.progress.clone();
        expected.inventory.held.0[Supply::Energy] = Wrapping(61);
        assert_eq!(room.departure_progress(), Remembered::from(&expected));
    }
}
