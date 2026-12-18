use super::{Content, Fault, Rules, Run, Scene, display, explosion, landing_site, zebes};
use crate::production::escape_departure::Output;
use crate::state::video::{Oam, Video};
use flow::modes::{
    CutEnd, CutOwner, CutTaken, DepartureScene, LoadAsk, LoaderWork, Publication, SceneObservation,
    StationObservation, StationOpening, StationStage, WorkDone, finish_scene_cut,
    schedule_scene_cut, take_loader_cut,
};
use scenes::blackout::FinishedPasses;
use scenes::explosion::state::ExplosionStage;
use scenes::zebes::HandOn;

impl Run {
    pub(super) fn load(
        &mut self,
        video: &mut Video,
        content: &Content,
        work: landing_site::Work,
    ) -> Result<Output, Fault> {
        let offered = match work {
            landing_site::Work::Open(_) => LoaderWork::Open,
            landing_site::Work::Hold
            | landing_site::Work::Transfer(_)
            | landing_site::Work::Drain => LoaderWork::Continue,
        };
        let mut departure = self.departure;
        let taken = take_loader_cut::<player::health::State, Oam>(&mut departure, offered);
        let destination = match (taken, departure.scene) {
            (CutTaken::LoaderOpens(entry), _) => entry.start,
            (CutTaken::LoaderContinues, DepartureScene::Loading { destination, .. }) => destination,
            _ => return Err(Fault::Timing),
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
                    video,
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
        Ok(Output::LandingSite)
    }

    pub(super) fn scene_cut(
        &mut self,
        (video, capacity): (&mut Video, types::WholeEnergy),
        content: &Content,
        rules: Rules,
        cut: &explosion::Cut,
    ) -> Result<Output, Fault> {
        let end = match cut {
            explosion::Cut::Finished { .. } => CutEnd::Finished,
            explosion::Cut::Unfinished { .. } => CutEnd::Unfinished,
        };
        let observation = match &self.scene {
            Scene::Station(station) => SceneObservation::Station(station_observation(station)),
            Scene::Flight(_) => SceneObservation::Flight,
        };
        let scheduled = schedule_scene_cut(&self.departure, observation);
        let opening = scheduled.station_display();
        if let Some(StationOpening::Select(view)) = opening.map(|display| display.opening) {
            display::opening(video, view);
        }
        let frame = zebes::Frame {
            rules: rules.flight,
            cut: match end {
                CutEnd::Finished => zebes::Cut::Finished,
                CutEnd::Unfinished => zebes::Cut::BorrowedLag,
            },
        };
        let (output, requested_load) = match (&mut self.scene, scheduled.owner()) {
            (Scene::Station(station), CutOwner::Station) => {
                let out = station
                    .advance(&content.station, rules.station, cut)
                    .map_err(Fault::Station)?;
                self.carry.station_pages(video, &out.pages)?;
                (Output::Explosion(Box::new(out)), false)
            }
            (Scene::Station(_), CutOwner::Flight) => {
                let entry = scheduled.flight_entry().ok_or(Fault::Timing)?;
                let mut flight = flight(entry.clone());
                flight.validate(&content.flight).map_err(Fault::Flight)?;
                let out = self.carry.flight_cut(
                    (video, &content.flight),
                    capacity,
                    &mut flight,
                    frame,
                )?;
                require_first_flight_cut(&out)?;
                self.scene = Scene::Flight(Box::new(flight));
                (Output::Zebes(Box::new(out)), false)
            }
            (Scene::Flight(flight), CutOwner::Flight) => {
                let out =
                    self.carry
                        .flight_cut((video, &content.flight), capacity, flight, frame)?;
                let requested_load = out.scene.requests.handoff.is_some();
                (Output::Zebes(Box::new(out)), requested_load)
            }
            _ => return Err(Fault::Timing),
        };
        let done = match (end, requested_load) {
            (CutEnd::Finished, true) => WorkDone::Finished(LoadAsk::Asked),
            (CutEnd::Unfinished, true) => return Err(Fault::Timing),
            (_, false) => WorkDone::without_request(end),
        };
        let mut random = shared_random::RandomSequence {
            number: shared_random::RandomNumber(self.carry.random),
        };
        let taken = finish_scene_cut(&mut self.departure, &mut random, scheduled, done);
        if matches!(taken, CutTaken::Refused) {
            return Err(Fault::Timing);
        }
        if let (Scene::Station(station), Output::Explosion(out), Some(display)) =
            (&self.scene, &output, opening)
            && let Publication::Publish(picture) = display.publication(done.end(), out)
        {
            display::station(video, station, picture);
        }
        self.carry.random = random.number.0;
        if done.end() == CutEnd::Finished {
            video.published = video.committed;
        }
        Ok(output)
    }
}

impl super::Carry {
    fn station_pages(
        &mut self,
        video: &mut Video,
        pages: &[explosion::Pages],
    ) -> Result<(), Fault> {
        for page in pages {
            self.station_page(video, page)?;
        }
        Ok(())
    }
}

const fn require_first_flight_cut(out: &zebes::Output) -> Result<(), Fault> {
    match out.scene.requests.handoff {
        Some(_) => Err(Fault::Timing),
        None => Ok(()),
    }
}

pub(super) fn station_observation(
    station: &explosion::State,
) -> StationObservation<player::health::State, Oam> {
    let stage = match station.scene.stage {
        ExplosionStage::Complete => return StationObservation::HandOnPending(hands_on(station)),
        ExplosionStage::Pending(dark) if dark.one_fewer().is_some() => StationStage::Dark,
        ExplosionStage::Pending(_) => StationStage::Setup,
        ExplosionStage::WaitingForMusic
        | ExplosionStage::Revealing
        | ExplosionStage::Station
        | ExplosionStage::Departing
        | ExplosionStage::Holding(_)
        | ExplosionStage::Dimming => StationStage::Running,
    };
    StationObservation::Stage(stage)
}

fn hands_on(station: &explosion::State) -> HandOn<player::health::State, Oam> {
    HandOn {
        finished: FinishedPasses(station.finished),
        health: station.health,
        subtitles: station.japanese_subtitles.0,
        palette: Box::new(station.colours.palette.clone()),
        sprites: station.oam,
        places: station.colours.effects.clone(),
        destination: station.destination,
    }
}

pub(super) fn flight(start: HandOn<player::health::State, Oam>) -> zebes::State {
    zebes::State::start(
        zebes::SceneSeed {
            finished: start.finished.0,
            health: start.health,
            colours: zebes::Colours {
                palette: *start.palette,
                effects: start.places,
            },
            oam: start.sprites,
            subtitles: start.subtitles,
        },
        start.destination,
    )
}
