use super::ReplaySpan;
use super::lag_schedule::{ModelWork, PagePublication};
use crate::replay::played::ReplayStop;
use flow::modes::OpeningMusicState;
use game::production::escape_departure;
use game::production::{SceneContent, SceneFrame};
pub(crate) mod carry;
pub(super) mod shaft;

use super::{
    Report, Stop, halted,
    rows::{Rows, SeededCuts},
};
use crate::replay::index::Checkpoints;
use crate::replay::landing_site::opening_work;
use crate::replay::{compared, data_failure, explosion, result::Outcome, zebes};
use game::production::played::departure::{Content, Fault, Input, Run};
use game::production::played::landing_site::{self, Work};
use game::production::{Production, ProductionFault, ProductionOutputs, Unsupported};
use oracle_record::FrameRecord;
use std::ops::ControlFlow;
use std::path::Path;

pub(crate) const MASKED: &[&str] = &[
    "interrupted cinematic setup frames",
    "flash scanline composition (E3)",
];

pub(super) fn play(
    rows: &mut Rows,
    path: &Path,
    previous: FrameRecord,
    span: &ReplaySpan,
) -> Result<Report, Outcome> {
    let window = span.seeded(previous);
    match shaft::starts(&window.seed)? {
        Some(_) => {
            let ReplayStop { held, stop } =
                through_shaft(shaft::seed(path, &window.seed)?, rows, window)?;
            Ok(rows.report(span.report_seed(SHAFT_SEED), held, stop))
        }
        None => {
            let mut production = admit_seed(path, &window.seed)?;
            let ReplayStop { held, stop } = through(
                &mut production,
                rows,
                DepartureRun {
                    window,
                    checkpoints: Checkpoints::Omitted,
                    #[cfg(test)]
                    carried: None,
                },
            )?;
            Ok(rows.report(span.report_seed(STATION_SEED), held, stop))
        }
    }
}

const SHAFT: &str = "shaft departure timing for the save and publication";
const STATION_WORK: &str = "departure timing and frame completion";
const STATION_EXTRA: &str = "extra completion during station setup";
const MUSIC_REPLY: &str = "post-service music queue reply";
const SPRITE_LOAD: &str = "Landing Site sprite load progress";

pub(super) fn through_shaft(
    shaft::ShaftSeed { world, content }: shaft::ShaftSeed,
    rows: &mut Rows,
    window: SeededCuts,
) -> Result<ReplayStop, Outcome> {
    let mut production = shaft::admit_owned(world, content, window.cuts.start().saturating_sub(1))?;
    through(
        &mut production,
        rows,
        DepartureRun {
            window,
            checkpoints: Checkpoints::Required,
            #[cfg(test)]
            carried: None,
        },
    )
}

fn admit_departure(rows: &mut Rows, input: &Input) {
    match input {
        Input::Loader(Work::Open(_)) => rows.admit(&[SPRITE_LOAD], &[]),
        Input::Loader(Work::Hold | Work::Transfer(_) | Work::Drain) => {}
        Input::Shaft { station, .. } => {
            rows.admit(&[SHAFT], &[]);
            admit_station(rows, station);
        }
        Input::Scene(station) => admit_station(rows, station),
    }
}

fn admit_station(rows: &mut Rows, work: &game::production::played::explosion::Cut) {
    rows.admit(&[STATION_WORK], MASKED);
    if let &game::production::played::explosion::Cut::Finished { frames, .. } = work {
        rows.admit(&[MUSIC_REPLY], &[]);
        if frames > 1 {
            rows.admit(&[STATION_EXTRA], &[]);
        }
    }
}

pub(super) struct DepartureRun {
    pub(super) window: SeededCuts,
    pub(super) checkpoints: Checkpoints,
    #[cfg(test)]
    pub(super) carried: Option<Production>,
}

pub(super) fn through(
    production: &mut Production,
    rows: &mut Rows,
    run: DepartureRun,
) -> Result<ReplayStop, Outcome> {
    let SeededCuts { seed, cuts } = run.window;
    let seeded = Departing {
        previous: seed,
        station: StationWitness::default(),
        held: 0,
        extra_finished: rows.extra_finished()?,
        checkpoints: run.checkpoints,
        #[cfg(test)]
        carried: run.carried,
    };
    match cuts
        .into_iter()
        .try_fold(seeded, |state, cut| state.cut(production, rows, cut))
    {
        ControlFlow::Continue(Departing { held, .. }) => Ok(ReplayStop {
            held,
            stop: Stop::End,
        }),
        ControlFlow::Break(stopped) => stopped,
    }
}

struct Departing {
    previous: FrameRecord,
    station: StationWitness,
    held: u64,
    extra_finished: Vec<u64>,
    checkpoints: Checkpoints,
    #[cfg(test)]
    carried: Option<Production>,
}

struct Received {
    cut: u64,
    current: FrameRecord,
    input: Input,
}

impl Departing {
    fn cut(
        mut self,
        production: &mut Production,
        rows: &mut Rows,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, Self> {
        let received = self.received(production, rows, cut)?;
        let restored = self.restore_point(production, rows, &received)?;
        let direct = production.advance(SceneFrame::Departure(&received.input).into());
        #[cfg(test)]
        self.check_carried_owners(&received.input, &direct, cut);
        if let Some(saved) = restored {
            ReplayStop::refuse_on(
                self.held,
                replays_alike(saved, &received, &direct, production),
            )?;
            halted(rows.checked_checkpoint(cut.saturating_sub(1)))?;
        }
        let output = departed(direct, self.held, cut)?;
        let observed = crate::replay::departure::ReceivingCut {
            previous: &self.previous,
            current: &received.current,
            cut,
        };
        let checked = self.station.check_outputs(production, &output, observed);
        let verified = checked.and_then(|()| check_carried(production, &received.current, cut));
        ReplayStop::refuse_on(self.held, verified)?;
        ControlFlow::Continue(self.next(rows, received, &output))
    }

    fn received(
        &self,
        production: &Production,
        rows: &mut Rows,
        cut: u64,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, Received> {
        let current = halted(rows.record(cut))?;
        halted(
            if current.video_frame == self.previous.video_frame.wrapping_add(1) {
                Ok(())
            } else {
                Err(data_failure(Some(cut), "departure row join"))
            },
        )?;
        let observed = crate::replay::departure::ReceivingCut {
            previous: &self.previous,
            current: &current,
            cut,
        };
        let input = halted(departure_input(production, observed, &self.extra_finished))?;
        admit_departure(rows, &input);
        ControlFlow::Continue(Received {
            cut,
            current,
            input,
        })
    }

    fn restore_point(
        &self,
        production: &Production,
        rows: &Rows,
        received: &Received,
    ) -> ControlFlow<Result<ReplayStop, Outcome>, Option<Production>> {
        let cut = received.cut;
        let restored = if rows.is_proving_checkpoints()
            || should_restore_shaft(self.checkpoints, &received.input)
        {
            Some(halted(shaft_checkpoint(production, cut))?)
        } else {
            None
        };
        #[cfg(test)]
        if rows.is_proving_checkpoints() && cut == tests::BLACKOUT_PUBLICATION_CUT {
            halted(tests::check_publication_rollback(
                production,
                &received.input,
                cut,
            ))?;
        }
        ControlFlow::Continue(restored)
    }

    fn next(self, rows: &mut Rows, received: Received, output: &ProductionOutputs) -> Self {
        let Received { cut, current, .. } = received;
        if let Some(work) = departure_work(output) {
            rows.lag_work(cut, &current, work);
        }
        Self {
            held: self.held.saturating_add(1),
            previous: current,
            ..self
        }
    }

    #[cfg(test)]
    fn check_carried_owners(
        &mut self,
        input: &Input,
        direct: &Result<ProductionOutputs, ProductionFault>,
        cut: u64,
    ) {
        if let Some(mut restored_owners) = self.carried.take() {
            let audio = restored_owners.transport().cloned();
            assert!(
                &restored_owners.advance(SceneFrame::Departure(input).into()) == direct,
                "shaft cut {cut} changed its output after restoring held owners"
            );
            assert!(
                restored_owners.transport() == audio.as_ref(),
                "shaft cut {cut} changed held audio"
            );
            super::tests::diagnostic(&format!(
                "SHAFT_OWNERS cut {cut} preserved its queued audio after restore"
            ));
        }
    }
}

fn replays_alike(
    mut saved: Production,
    received: &Received,
    direct: &Result<ProductionOutputs, ProductionFault>,
    production: &Production,
) -> Result<(), Outcome> {
    let replayed = saved.advance(SceneFrame::Departure(&received.input).into());
    if &replayed == direct && &saved == production {
        Ok(())
    } else {
        Err(Outcome::CheckpointFailure { cut: received.cut })
    }
}

fn departed(
    direct: Result<ProductionOutputs, ProductionFault>,
    held: u64,
    cut: u64,
) -> ControlFlow<Result<ReplayStop, Outcome>, ProductionOutputs> {
    match direct {
        Ok(output) => ControlFlow::Continue(output),
        Err(ProductionFault::Unsupported(Unsupported::Departure(Fault::LandingSiteStart))) => {
            ControlFlow::Break(Ok(ReplayStop::refused(
                held,
                Outcome::Unsupported {
                    cut: Some(cut),
                    dependency: "Landing Site room entry and player placement".into(),
                },
            )))
        }
        Err(fault) => ControlFlow::Break(Err(data_failure(
            Some(cut),
            &format!("departure advance {}", crate::replay::failure_text(&fault)),
        ))),
    }
}

fn departure_input(
    production: &Production,
    observed: crate::replay::departure::ReceivingCut,
    extra_finished: &[u64],
) -> Result<Input, Outcome> {
    match production.departure().filter(|run| run.is_loading()) {
        Some(loader) => Ok(Input::Loader(landing_work(loader, observed.current)?)),
        None => playing_input(production, observed, extra_finished),
    }
}

fn playing_input(
    production: &Production,
    observed: crate::replay::departure::ReceivingCut,
    extra_finished: &[u64],
) -> Result<Input, Outcome> {
    use game::production::played::explosion::Cut;
    let crate::replay::departure::ReceivingCut {
        previous, current, ..
    } = observed;
    let timing = if super::is_finished(current) {
        Cut::Finished {
            music: crate::replay::music_request::reply(&current.wram)?,
            frames: if extra_finished.contains(&current.index) {
                2
            } else {
                1
            },
        }
    } else {
        Cut::Unfinished
    };
    Ok(match production.departure() {
        Some(_) => Input::Scene(timing),
        None => Input::Shaft {
            work: crate::replay::blackout::work(
                previous,
                current,
                crate::replay::blackout::Elevator::Continuing,
            )?,
            station: timing,
        },
    })
}

fn check_carried(production: &Production, current: &FrameRecord, cut: u64) -> Result<(), Outcome> {
    if let Some(run) = production.departure() {
        carry::check(run, production, current, cut)?;
    }
    shaft::check_cartridge(production, current, cut)
}

fn departure_work(output: &ProductionOutputs) -> Option<ModelWork> {
    Some(match output.escape()? {
        escape_departure::Output::Blackout(blackout) => ModelWork::Blackout {
            vram_transfers_published: blackout.regular_publication.len(),
            requests: blackout.requests.len(),
        },
        escape_departure::Output::Explosion(explosion) => ModelWork::Station {
            page_transfers: explosion.pages.len(),
            events: explosion.scene.events.len(),
        },
        escape_departure::Output::Zebes(zebes) => ModelWork::FlightToZebes {
            sprites_drawn: zebes.scene.picture.sprites.len(),
            page_publication: match zebes.scene.requests.pages {
                Some(_) => PagePublication::Published,
                None => PagePublication::NotPublished,
            },
        },
        escape_departure::Output::LandingSite => ModelWork::LandingLoad,
    })
}

fn should_restore_shaft(checkpoints: Checkpoints, input: &Input) -> bool {
    use game::production::blackout::{Cut, Work};
    checkpoints == Checkpoints::Required
        && matches!(
            input,
            Input::Shaft {
                work: Cut {
                    work: Work::VerticalEnded | Work::SaveCompleted,
                    ..
                },
                ..
            }
        )
}

fn shaft_checkpoint(production: &Production, cut: u64) -> Result<Production, Outcome> {
    let saved = production
        .save()
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    let restored = production
        .restore_from(&saved)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    if &restored == production {
        Ok(restored)
    } else {
        Err(Outcome::CheckpointFailure { cut })
    }
}

#[derive(Default)]
struct StationWitness {
    observed: explosion::Observed,
}

impl StationWitness {
    fn check_outputs(
        &mut self,
        production: &Production,
        output: &ProductionOutputs,
        observed: crate::replay::departure::ReceivingCut<'_>,
    ) -> Result<(), Outcome> {
        let crate::replay::departure::ReceivingCut {
            previous,
            current,
            cut,
        } = observed;
        match output.escape() {
            Some(escape_departure::Output::Blackout(blackout)) => {
                shaft::check(production, blackout, observed)
            }
            Some(escape_departure::Output::Explosion(explosion)) => {
                let assets = match &production.content().scene {
                    Some(SceneContent::Escape(escape)) => Ok(&escape.departure),
                    Some(SceneContent::Departure(assets)) => Ok(assets.as_ref()),
                    _ => Err(data_failure(Some(cut), "departure content")),
                }?;
                compared(
                    cut,
                    &self.observed.read(previous, current)?.fields,
                    &explosion::actual(production, Some(explosion), &assets.station)?,
                )
            }
            Some(escape_departure::Output::Zebes(zebes)) => compared(
                cut,
                &zebes::expected(previous, current)?.fields,
                &zebes::actual(production, zebes)?,
            ),
            Some(escape_departure::Output::LandingSite) => {
                crate::replay::departure::check_receiving(production, observed)
            }
            None => Err(data_failure(Some(cut), "departure output scope")),
        }
    }
}

const STATION_SEED: &[&str] = &[
    "elevator blackout, completed save, Health, destination, caption, shaft room, explored maps, RNG and video memory",
];
const SHAFT_SEED: &[&str] = &[
    "shaft awaiting vblank end, including the queued picture, cartridge before the write, room and live video",
];

pub(crate) use shaft::starts as shaft_starts;

fn landing_work(run: &Run, record: &FrameRecord) -> Result<Work, Outcome> {
    match run.carry.landing.phase() {
        landing_site::Phase::Pending => Ok(Work::Open(opening_work(record)?)),
        landing_site::Phase::Sprites(_) => Ok(Work::Hold),
        landing_site::Phase::Ready => Err(data_failure(
            Some(record.index),
            "Landing Site graphics already drained",
        )),
    }
}

fn admit_seed(path: &Path, record: &FrameRecord) -> Result<Production, Outcome> {
    let DepartureSeed {
        world: seed,
        content,
    } = seed(path, record)?;
    let production = Production::admit_scene_state(
        seed,
        SceneContent::Departure(Box::new(content)),
        game::production::Rules::default(),
    )
    .map_err(|why| intake_failure("departure", record.index, &why))?;
    Ok(production)
}

fn intake_failure(scene: &str, cut: u64, why: &game::production::AdmissionFault) -> Outcome {
    data_failure(
        Some(cut),
        &format!("{scene} intake {}", crate::replay::failure_text(why)),
    )
}

pub(crate) struct DepartureSeed {
    pub(crate) world: game::State<OpeningMusicState>,
    pub(crate) content: Content,
}

pub(crate) fn seed(path: &Path, record: &FrameRecord) -> Result<DepartureSeed, Outcome> {
    let content = Content::from_cartridge(&crate::replay::cartridge::load(path)?);
    let station = explosion::seed_state(record, &content.station)?;
    Ok(DepartureSeed {
        world: carry::origin(station, record)?,
        content,
    })
}

#[cfg(test)]
mod tests;
