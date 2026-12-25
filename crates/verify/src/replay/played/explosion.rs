use super::lag_schedule::{ModelWork, PagePublication};
use crate::replay::played::ReplayStop;
use game::production::escape_departure;
use game::production::{SceneContent, SceneFrame};
pub(crate) mod carry;
pub(super) mod shaft;

use super::{
    Report, Stop,
    rows::{ReportSeed, Rows, SeededCuts},
};
use crate::replay::index::Checkpoints;
use crate::replay::landing_site::opening_work;
use crate::replay::{compared, data_failure, explosion, result::Outcome, zebes};
use game::production::played::departure::{Content, Fault, Input, Run};
use game::production::played::landing_site::{self, Work};
use game::production::{Production, ProductionFault, ProductionOutputs, Unsupported};
use oracle_record::FrameRecord;
use std::path::Path;

pub(crate) const MASKED: &[&str] = &[
    "interrupted cinematic setup frames",
    "flash scanline composition (E3)",
];

pub(crate) fn play(
    rows: &mut Rows<'_>,
    path: &Path,
    previous: FrameRecord,
    (row, start, end): (&str, u64, u64),
) -> Result<Report, Outcome> {
    let (held, stop, seed_held) = if shaft::starts(&previous)?.is_some() {
        let (shaft, assets) = shaft::seed(path, &previous)?;
        let ReplayStop { held, stop } = through_shaft(
            (shaft, assets),
            rows,
            SeededCuts {
                seed: previous,
                cuts: start.saturating_add(1)..=end,
            },
        )?;
        (held, stop, SHAFT_SEED)
    } else {
        let mut production = admit_seed(path, &previous)?;
        let ReplayStop { held, stop } = through(
            &mut production,
            rows,
            DepartureRun {
                window: SeededCuts {
                    seed: previous,
                    cuts: start.saturating_add(1)..=end,
                },
                checkpoints: Checkpoints::Omitted,
                #[cfg(test)]
                carried: None,
            },
        )?;
        (held, stop, STATION_SEED)
    };
    Ok(rows.report(
        ReportSeed {
            row,
            start,
            seed_held,
        },
        held,
        stop,
    ))
}

const SHAFT: &str = "shaft departure timing for the save and publication";
const STATION_WORK: &str = "departure timing and frame completion";
const STATION_EXTRA: &str = "extra completion during station setup";
const MUSIC_REPLY: &str = "post-service music queue reply";
const SPRITE_LOAD: &str = "Landing Site sprite load progress";

pub(super) fn through_shaft(
    (shaft, assets): (game::State, escape_departure::Content),
    rows: &mut Rows<'_>,
    window: SeededCuts,
) -> Result<ReplayStop, Outcome> {
    let mut production = shaft::admit_owned(shaft, assets, window.cuts.start().saturating_sub(1))?;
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

fn admit_departure(rows: &mut Rows<'_>, input: &Input) {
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

fn admit_station(rows: &mut Rows<'_>, work: &game::production::played::explosion::Cut) {
    rows.admit(&[STATION_WORK], MASKED);
    if let game::production::played::explosion::Cut::Finished { frames, .. } = work {
        rows.admit(&[MUSIC_REPLY], &[]);
        if *frames > 1 {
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
    rows: &mut Rows<'_>,
    run: DepartureRun,
) -> Result<ReplayStop, Outcome> {
    let SeededCuts {
        seed: mut previous,
        cuts,
    } = run.window;
    #[cfg(test)]
    let mut carried = run.carried;
    let extra_finished = rows.extra_finished()?;
    let mut station = StationWitness::default();
    let mut held = 0_u64;
    for cut in cuts {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "departure row join"));
        }
        let observed = crate::replay::departure::ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let input = departure_input(production, observed, &extra_finished)?;
        admit_departure(rows, &input);
        let restore = rows.proving_checkpoints() || should_restore_shaft(run.checkpoints, &input);
        let restored = if restore {
            Some(shaft_checkpoint(production, cut)?)
        } else {
            None
        };
        #[cfg(test)]
        if rows.proving_checkpoints() && cut == tests::BLACKOUT_PUBLICATION_CUT {
            tests::check_native_publication_rollback(production, &input, cut)?;
        }
        let direct = production.advance(SceneFrame::Departure(&input).into());
        #[cfg(test)]
        if let Some(mut restored_owners) = carried.take() {
            let audio = restored_owners.transport().cloned();
            assert!(
                restored_owners.advance(SceneFrame::Departure(&input).into()) == direct,
                "shaft cut {cut} changed its output after restoring held owners"
            );
            assert!(
                restored_owners.transport() == audio.as_ref(),
                "shaft cut {cut} changed held audio"
            );
            super::tests::diagnostic(format_args!(
                "SHAFT_OWNERS cut {cut} preserved its queued audio after restore"
            ));
        }
        if let Some(mut saved) = restored {
            let replayed = saved.advance(SceneFrame::Departure(&input).into());
            let failure = || Outcome::CheckpointFailure { cut };
            match (replayed == direct, saved == *production) {
                (true, true) => rows.checked_checkpoint(cut.saturating_sub(1))?,
                _ => return Ok(ReplayStop::refused(held, failure())),
            }
        }
        let output = match direct {
            Ok(output) => output,
            Err(ProductionFault::Unsupported(Unsupported::Departure(Fault::LandingSiteStart))) => {
                return Ok(ReplayStop::refused(
                    held,
                    Outcome::Unsupported {
                        cut: Some(cut),
                        dependency: "Landing Site room entry and player placement".into(),
                    },
                ));
            }
            Err(fault) => {
                return Err(data_failure(
                    Some(cut),
                    &format!("departure advance {}", crate::replay::failure_text(&fault)),
                ));
            }
        };
        let checked = station.check_outputs(production, &output, observed);
        let verified = checked.and_then(|()| check_carried(production, &current, cut));
        if let Err(why) = verified {
            return Ok(ReplayStop::refused(held, why));
        }
        if let Some(work) = departure_work(&output) {
            rows.lag_work(cut, &current, work);
        }
        held = held.saturating_add(1);
        previous = current;
    }
    Ok(ReplayStop {
        held,
        stop: Stop::End,
    })
}

fn departure_input(
    production: &Production,
    observed: crate::replay::departure::ReceivingCut,
    extra_finished: &[u64],
) -> Result<Input, Outcome> {
    use game::production::played::explosion::Cut;
    let crate::replay::departure::ReceivingCut {
        previous, current, ..
    } = observed;
    if let Some(loader) = production.departure().filter(|run| run.loading()) {
        return Ok(Input::Loader(landing_work(loader, current)?));
    }
    let timing = if super::finished(current) {
        Cut::Finished {
            music: crate::replay::music_request::reply(&current.wram)?,
            frames: if extra_finished.binary_search(&current.index).is_ok() {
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
        let video = production
            .video()
            .ok_or_else(|| data_failure(Some(cut), "departure video"))?;
        let progress = production
            .world()
            .progress
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "departure progress"))?;
        let clock = production
            .world()
            .frame_clock
            .ok_or_else(|| data_failure(Some(cut), "departure clock"))?;
        carry::check((run, video, progress, clock), current, cut)?;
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
    let fail = || Outcome::CheckpointFailure { cut };
    let saved = production.save().map_err(|_| fail())?;
    let restored = production.restore_from(&saved).map_err(|_| fail())?;
    if restored == *production {
        Ok(restored)
    } else {
        Err(fail())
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
                    Some(SceneContent::Escape(escape)) => &escape.departure,
                    Some(SceneContent::Departure(assets)) => assets,
                    _ => return Err(data_failure(Some(cut), "departure content")),
                };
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
    let (seed, content) = seed(path, record)?;
    let production = Production::admit_scene_state(
        seed,
        SceneContent::Departure(Box::new(content)),
        game::production::Rules::default(),
    )
    .map_err(|why| {
        data_failure(
            Some(record.index),
            &format!("departure intake {}", crate::replay::failure_text(&why)),
        )
    })?;
    Ok(production)
}

pub(crate) fn seed(path: &Path, record: &FrameRecord) -> Result<(game::State, Content), Outcome> {
    let content = Content::from_cartridge(&crate::replay::cartridge::load(path)?);
    let station = explosion::seed_state(record, &content.station)?;
    Ok((carry::origin(station, record)?, content))
}

#[cfg(test)]
mod tests;
