use super::{Content, Fault, Rules, Run, Scene, Scope, display, explosion, landing_site, zebes};
use crate::production::escape_departure::Output;
use crate::production::played::frame;
use crate::state::video::{Oam, Video};
use flow::modes::{
    CutEnd, CutOwner, CutTaken, DepartureScene, LoadAsk, LoaderWork, Publication, SceneObservation,
    StationOpening, WorkDone, finish_scene_cut, schedule_scene_cut, take_loader_cut,
};
use scenes::blackout::FinishedPasses;
use scenes::explosion::state::ExplosionStage;
use scenes::zebes::HandOn;

impl Rules {
    pub(in crate::production) fn check_capacity(self) -> Result<(), Fault> {
        let carried = self.station.effects.places;
        if carried == self.flight.effects.places {
            Ok(())
        } else {
            Err(Fault::Flight(zebes::Fault::ColourEffect(
                effects::palette::Unsupported::WrongPlaceCount(usize::from(carried.get())),
            )))
        }
    }
}

pub(super) fn check_station(
    station: &explosion::State,
    content: &Content,
    rules: Rules,
) -> Result<(), Fault> {
    rules.check_capacity()?;
    if station.model.scene.stage == ExplosionStage::Complete {
        effects::palette::check_state(
            &station.model.places,
            &content.flight.art.effects,
            rules.flight.effects,
        )
        .map_err(zebes::Fault::ColourEffect)
        .map_err(Fault::Flight)
    } else {
        Ok(())
    }
}

impl Run {
    pub(super) fn load(
        &mut self,
        frame::Screen { video, clock }: frame::Screen<'_>,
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
            (CutTaken::LoaderOpens(entry), _) => Ok(entry.start),
            (CutTaken::LoaderContinues, DepartureScene::Loading { destination, .. }) => {
                Ok(destination)
            }
            _ => Err(Fault::Timing),
        }?;
        pending_start(self.carry.landing.phase())?;
        self.carry
            .landing
            .advance(
                destination,
                landing_site::Loader {
                    random: &mut clock.random,
                    video,
                    content: &content.landing,
                },
                work,
            )
            .map_err(Fault::Landing)?;
        self.departure = departure;
        Ok(Output::LandingSite)
    }

    pub(super) fn scene_cut(
        &mut self,
        frame::Screen { video, clock }: frame::Screen<'_>,
        Scope {
            progress,
            content,
            rules,
        }: Scope<'_>,
        cut: &explosion::Cut,
    ) -> Result<Output, Fault> {
        let capacity = progress.inventory.supplies.energy_capacity;
        let end = match cut {
            explosion::Cut::Finished { .. } => CutEnd::Finished,
            explosion::Cut::Unfinished => CutEnd::Unfinished,
        };
        let observation = match &self.scene {
            Scene::Station(station) => SceneObservation::Station(
                station
                    .model
                    .observe(
                        FinishedPasses(clock.finished_frames),
                        Some(&content.station.scene.tracks),
                    )
                    .map_err(explosion::Fault::Scene)
                    .map_err(Fault::Station)?,
            ),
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
            capacity,
        };
        let output = match (&mut self.scene, scheduled.owner()) {
            (Scene::Station(station), CutOwner::Station) => {
                let _ = opening.ok_or(Fault::Timing)?;
                let out = station
                    .advance(
                        explosion::StationScope {
                            content: &content.station,
                            rules: rules.station,
                        },
                        clock,
                        cut,
                    )
                    .map_err(Fault::Station)?;
                self.carry.station_pages(video, &out.pages)?;
                Ok(Output::Explosion(Box::new(out)))
            }
            (Scene::Station(_), CutOwner::Flight) => {
                let entry = scheduled.flight_entry().ok_or(Fault::Timing)?;
                let mut flight = flight(entry.clone());
                flight
                    .validate(&content.flight, rules.flight)
                    .map_err(Fault::Flight)?;
                let out = flight
                    .advance(frame::Screen { video, clock }, &content.flight, frame)
                    .map_err(Fault::Flight)?;
                require_flight_start(&out)?;
                self.scene = Scene::Flight(Box::new(flight));
                Ok(Output::Zebes(Box::new(out)))
            }
            (Scene::Flight(flight), CutOwner::Flight) => {
                let out = flight
                    .advance(frame::Screen { video, clock }, &content.flight, frame)
                    .map_err(Fault::Flight)?;
                Ok(Output::Zebes(Box::new(out)))
            }
            _ => Err(Fault::Timing),
        }?;
        let done = scene_work_done(&output, end)?;
        let taken = finish_scene_cut(&mut self.departure, &mut clock.random, scheduled, done);
        taken_cut(&taken)?;
        if let Scene::Station(station) = &self.scene {
            check_station(station, content, rules)?;
        }
        if let (Scene::Station(station), Output::Explosion(out), Some(display)) =
            (&self.scene, &output, opening)
        {
            publish_station(video, station, display.publication(done.end(), out));
        }
        if done.end() == CutEnd::Finished {
            video.publish_committed();
        }
        Ok(output)
    }
}

const fn pending_start(phase: landing_site::LoadPhase) -> Result<(), Fault> {
    if matches!(phase, landing_site::LoadPhase::Pending) {
        Ok(())
    } else {
        Err(Fault::LandingSiteStart)
    }
}

const fn taken_cut<Health, Sprites>(taken: &CutTaken<Health, Sprites>) -> Result<(), Fault> {
    if matches!(taken, CutTaken::Refused) {
        Err(Fault::Timing)
    } else {
        Ok(())
    }
}

const fn scene_work_done(output: &Output, end: CutEnd) -> Result<WorkDone, Fault> {
    match output {
        Output::Zebes(out) => match out.scene.requests.handoff {
            Some(_) => match end {
                CutEnd::Finished => Ok(WorkDone::Finished(LoadAsk::Asked)),
                CutEnd::Unfinished => Err(Fault::Timing),
            },
            None => Ok(WorkDone::without_request(end)),
        },
        Output::Blackout(_) | Output::Explosion(_) | Output::LandingSite => {
            Ok(WorkDone::without_request(end))
        }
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

const fn require_flight_start(out: &zebes::Output) -> Result<(), Fault> {
    match out.scene.requests.handoff {
        Some(_) => Err(Fault::Timing),
        None => Ok(()),
    }
}

pub(super) fn flight(start: HandOn<player::health::State, Oam>) -> zebes::State {
    zebes::State::start(
        zebes::SceneSeed {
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

fn publish_station(
    video: &mut Video,
    station: &explosion::State,
    publication: Publication<&explosion::Output>,
) {
    if let Publication::Publish(picture) = publication {
        display::station(video, station, picture);
    }
}
