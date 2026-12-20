use super::lag_schedule::ModelWork;
use flow::modes::StationOpening;
use game::production::escape_departure::Output as EscapeOutput;
use game::production::{SceneContent, SceneFrame};
pub(crate) mod carry;
pub(super) mod shaft;

use super::{Report, Stop, rows::Rows};
use crate::replay::index::Checkpoints;
use crate::replay::{compared, data_failure, explosion, result::Outcome, zebes};
use game::exact::direct_dma::TransferPosition;
use game::production::played::departure::{Content, Fault, Input, Run};
use game::production::played::landing_site::{self, Work};
use game::production::{Production, ProductionFault, ProductionOutputs, Unsupported};
use oracle_record::FrameRecord;
use render::CinematicView;
use std::path::Path;

pub(crate) const MASKED: &[&str] = &[
    "in-progress cinematic setup transfers",
    "E3 flash scanline composition and retained HDMA channels 2 and 3",
];

pub(crate) fn play(
    rows: &mut Rows<'_>,
    path: &Path,
    previous: FrameRecord,
    (row, start, end): (&str, u64, u64),
) -> Result<Report, Outcome> {
    let (held, stop, seed_held) = if shaft::starts(&previous)? {
        let (shaft, assets) = shaft::seed(path, &previous)?;
        let (held, stop) = through_shaft(
            (shaft, assets),
            rows,
            (previous, start.saturating_add(1)..=end),
        )?;
        (held, stop, SHAFT_SEED)
    } else {
        let (production, assets) = admit_seed(path, &previous)?;
        let (held, stop) = through(
            (production, &assets, Checkpoints::Omitted),
            rows,
            (previous, start.saturating_add(1)..=end),
            #[cfg(test)]
            None,
        )?;
        (held, stop, STATION_SEED)
    };
    Ok(Report {
        row: row.to_owned(),
        start,
        held,
        stop,
        seed_held,
        borrowed: &[
            "T1 work completion",
            "post-service music queue reply",
            "T1 accepted and selected bytes during direct DMA",
        ],
        masked: MASKED,
    })
}

pub(crate) fn through_shaft(
    (shaft, assets): (game::State, game::production::escape_departure::Content),
    rows: &mut Rows<'_>,
    window: (FrameRecord, core::ops::RangeInclusive<u64>),
) -> Result<(u64, Stop), Outcome> {
    let departure = assets.departure.clone();
    let production = shaft::admit_owned(shaft, assets, window.1.start().saturating_sub(1))?;
    through_admitted_shaft(
        (production, departure),
        rows,
        window,
        #[cfg(test)]
        None,
    )
}

pub(super) fn through_admitted_shaft(
    (production, departure): (Production, Content),
    rows: &mut Rows<'_>,
    window: (FrameRecord, core::ops::RangeInclusive<u64>),
    #[cfg(test)] carried: Option<Production>,
) -> Result<(u64, Stop), Outcome> {
    through(
        (production, &departure, Checkpoints::Required),
        rows,
        window,
        #[cfg(test)]
        carried,
    )
}

fn through(
    (mut production, assets, checkpoints): (Production, &Content, Checkpoints),
    rows: &mut Rows<'_>,
    (mut previous, cuts): (FrameRecord, core::ops::RangeInclusive<u64>),
    #[cfg(test)] mut carried: Option<Production>,
) -> Result<(u64, Stop), Outcome> {
    let mut station = StationWitness::default();
    let mut held = 0_u64;
    for cut in cuts {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "departure row join"));
        }
        let timing = explosion::timing(&previous, &current)?;
        let input = departure_input(&production, (&previous, &current), assets, timing.clone())?;
        let restore = rows.proving_checkpoints() || checks_shaft_cut(checkpoints, &input);
        let restored = if restore {
            Some(shaft_checkpoint(&production, cut)?)
        } else {
            None
        };
        #[cfg(test)]
        if rows.proving_checkpoints() && cut == tests::BLACKOUT_PUBLICATION_CUT {
            tests::check_native_publication_rollback(&production, &input, cut)?;
        }
        let direct = production.advance(SceneFrame::Departure(&input).into());
        #[cfg(test)]
        if let Some(mut carried) = carried.take() {
            let audio = carried.transport().cloned();
            assert!(
                carried.advance(SceneFrame::Departure(&input).into()) == direct,
                "shaft cut {cut} changed its output after restoring held owners"
            );
            assert!(
                carried.transport() == audio.as_ref(),
                "shaft cut {cut} changed held audio"
            );
            super::tests::diagnostic(format_args!(
                "SHAFT_OWNERS cut {cut} preserved its queued audio after restore"
            ));
        }
        let resumed = restored.map(|mut saved| {
            let replayed = saved.advance(SceneFrame::Departure(&input).into());
            replayed == direct && saved == production
        });
        match resumed {
            Some(false) => return Ok((held, Stop::At(Outcome::CheckpointFailure { cut }))),
            Some(true) => rows.checked_checkpoint(cut.saturating_sub(1))?,
            None => {}
        }
        let output = match direct {
            Ok(output) => output,
            Err(ProductionFault::Unsupported(Unsupported::Departure(Fault::Landing(
                landing_site::Fault::Dma(game::exact::direct_dma::Fault::Source),
            )))) => {
                return Ok((
                    held,
                    Stop::At(Outcome::Unsupported {
                        cut: Some(cut),
                        dependency:
                            "Landing Site sprite DMA needs the live source after the ROM bank wraps"
                                .into(),
                    }),
                ));
            }
            Err(ProductionFault::Unsupported(Unsupported::Departure(Fault::LandingSiteStart))) => {
                return Ok((
                    held,
                    Stop::At(Outcome::Unsupported {
                        cut: Some(cut),
                        dependency: "Health PlayStarts moment in the Landing Site load".into(),
                    }),
                ));
            }
            Err(fault) => {
                return Err(data_failure(
                    Some(cut),
                    &format!("departure advance {}", crate::replay::failure_text(&fault)),
                ));
            }
        };
        let observed = crate::replay::departure::ReceivingCut {
            previous: &previous,
            current: &current,
            cut,
        };
        let checked = station.check_outputs((&production, &output), observed, (assets, rows));
        let checked = checked.and_then(|()| check_carried(&production, &current, &timing, cut));
        if let Err(why) = checked {
            return Ok((held, Stop::At(why)));
        }
        if let Some(work) = departure_work(&output) {
            rows.lag_work(cut, &current, work);
        }
        held = held.saturating_add(1);
        previous = current;
    }
    Ok((held, Stop::End))
}

fn departure_input(
    production: &Production,
    (previous, current): (&FrameRecord, &FrameRecord),
    assets: &Content,
    timing: game::production::played::explosion::Cut,
) -> Result<Input, Outcome> {
    Ok(match production.departure() {
        Some(run) if run.loading() => Input::Loader(landing_work(run, current, &assets.landing)?),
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

fn check_carried(
    production: &Production,
    current: &FrameRecord,
    timing: &game::production::played::explosion::Cut,
    cut: u64,
) -> Result<(), Outcome> {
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
        carry::check((run, video, progress, clock), current, timing, cut)?;
    }
    shaft::check_cartridge(production, current, cut)
}

fn departure_work(output: &ProductionOutputs) -> Option<ModelWork> {
    if let Some(EscapeOutput::Blackout(output)) = output.escape() {
        Some(ModelWork::Blackout {
            vram_transfers_published: output.regular_publication.len(),
            requests: output.requests.len(),
        })
    } else if let Some(EscapeOutput::Explosion(output)) = output.escape() {
        Some(ModelWork::Station {
            page_transfers: output.pages.len(),
            events: output.scene.events.len(),
        })
    } else if let Some(EscapeOutput::Zebes(output)) = output.escape() {
        Some(ModelWork::FlightToZebes {
            sprites_drawn: output.scene.picture.sprites.len(),
            pages_published: output.pages.is_some(),
        })
    } else if matches!(output.escape(), Some(EscapeOutput::LandingSite)) {
        Some(ModelWork::LandingLoad)
    } else {
        None
    }
}

fn checks_shaft_cut(checkpoints: Checkpoints, input: &Input) -> bool {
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
    if restored != *production {
        return Err(Outcome::CheckpointFailure { cut });
    }
    Ok(restored)
}

#[derive(Default)]
struct StationWitness {
    observed: explosion::Observed,
    plane: explosion::HeldPlane,
}

impl StationWitness {
    fn check_outputs(
        &mut self,
        (production, output): (&Production, &ProductionOutputs),
        observed: crate::replay::departure::ReceivingCut<'_>,
        (assets, rows): (&Content, &mut Rows<'_>),
    ) -> Result<(), Outcome> {
        let crate::replay::departure::ReceivingCut {
            previous,
            current,
            cut,
        } = observed;
        if let Some(EscapeOutput::Blackout(output)) = output.escape() {
            shaft::check(production, output, observed)
        } else if let Some(EscapeOutput::Explosion(output)) = output.escape() {
            check_station_opening(rows, observed, output.opening)?;
            compared(
                cut,
                &self.observed.read(previous, current)?.fields,
                &explosion::actual(production, Some(output), &mut self.plane, &assets.station)?,
            )
        } else if let Some(EscapeOutput::Zebes(output)) = output.escape() {
            compared(
                cut,
                &zebes::expected(previous, current)?.fields,
                &zebes::actual(production, output)?,
            )
        } else if matches!(output.escape(), Some(EscapeOutput::LandingSite)) {
            crate::replay::departure::check_receiving(production, observed, &assets.landing, rows)
        } else {
            Err(data_failure(Some(cut), "departure output scope"))
        }
    }
}

fn check_station_opening(
    rows: &mut Rows<'_>,
    observed: crate::replay::departure::ReceivingCut<'_>,
    actual: StationOpening,
) -> Result<(), Outcome> {
    let crate::replay::departure::ReceivingCut {
        previous,
        current,
        cut,
    } = observed;
    let (row, local) = rows.place(cut)?;
    let expected = match (row.as_str(), local) {
        ("chain-any-0011-DF45", 250) => StationOpening::Keep,
        ("chain-any-0011-DF45", 251) => StationOpening::Select(CinematicView::ShipAndSprites),
        _ => return Ok(()),
    };
    let shadow = |record| -> Result<_, Outcome> {
        Ok([
            explosion::byte(record, 0x55)?,
            explosion::byte(record, 0x69)?,
            explosion::byte(record, 0x6b)?,
        ])
    };
    let current_view = shadow(current)?;
    let native_holds = match expected {
        StationOpening::Keep => current_view == shadow(previous)?,
        StationOpening::Select(_) => {
            let [mode, main, sub] = current_view;
            [mode & 7, main & 0x1f, sub & 0x1f] == [7, 0x11, 0]
        }
    };
    if !native_holds || explosion::byte(current, 0x51)? & 0x80 == 0 {
        return Err(data_failure(Some(cut), "station opening display shadows"));
    }
    if actual != expected {
        return Err(Outcome::Difference {
            cut,
            field: "explosion.opening".into(),
        });
    }
    Ok(())
}

const STATION_SEED: &[&str] = &[
    "elevator blackout, completed save, Health, destination, caption, shaft room, explored maps, RNG and video memory",
];
const SHAFT_SEED: &[&str] = &[
    "shaft awaiting vblank end, including the queued picture, cartridge before the write, room and live video",
];

pub(crate) use shaft::{interrupted as shaft_interrupted, starts as shaft_starts};

pub(crate) fn receiving_work(
    record: &FrameRecord,
    graphics: &data::assets::landing_site::Graphics,
) -> Result<Work, Outcome> {
    let channel = crate::replay::landing_site::channel(record.ppu.dma[1]);
    let accepted = graphics
        .sprite_length
        .checked_sub(channel.count)
        .ok_or_else(|| data_failure(Some(record.index), "landing DMA remaining count"))?;
    let ahead = channel
        .source
        .wrapping_sub(graphics.sprite_source.offset)
        .wrapping_sub(accepted);
    if channel.source_bank != graphics.sprite_source.bank
        || ahead > 1
        || !matches!(record.cut, oracle_record::Cut::VblankWithoutNmi)
    {
        return Err(data_failure(
            Some(record.index),
            "landing DMA read selection",
        ));
    }
    Ok(Work::Open(if ahead == 1 {
        TransferPosition::ReadSelected(accepted)
    } else {
        TransferPosition::BetweenReads(accepted)
    }))
}

fn landing_work(
    run: &Run,
    record: &FrameRecord,
    graphics: &data::assets::landing_site::Graphics,
) -> Result<Work, Outcome> {
    match run.carry.landing.phase() {
        landing_site::Phase::Pending => receiving_work(record, graphics),
        landing_site::Phase::Sprites(transfer) => {
            let channel = crate::replay::landing_site::channel(record.ppu.dma[1]);
            if channel.source_bank != transfer.source.bank {
                return Ok(Work::Transfer(TransferPosition::BetweenReads(
                    transfer.length,
                )));
            }
            let Work::Open(position) = receiving_work(record, graphics)? else {
                return Err(data_failure(Some(record.index), "landing transfer receipt"));
            };
            Ok(Work::Transfer(position))
        }
        landing_site::Phase::Ready => Err(data_failure(
            Some(record.index),
            "Landing Site graphics already drained",
        )),
    }
}

pub(crate) fn state(production: &Production, cut: u64) -> Result<&Run, Outcome> {
    let Some(run) = production.departure() else {
        return Err(data_failure(Some(cut), "departure state"));
    };
    Ok(run)
}

fn admit_seed(path: &Path, record: &FrameRecord) -> Result<(Production, Content), Outcome> {
    let (seed, content) = seed(path, record)?;
    let production = Production::admit_scene_state(
        seed,
        SceneContent::Departure(Box::new(content.clone())),
        game::production::Rules::default(),
    )
    .map_err(|why| {
        data_failure(
            Some(record.index),
            &format!("departure intake {}", crate::replay::failure_text(&why)),
        )
    })?;
    Ok((production, content))
}

pub(crate) fn seed(path: &Path, record: &FrameRecord) -> Result<(game::State, Content), Outcome> {
    let content = departure_content(&crate::replay::cartridge::load(path)?);
    let station = explosion::seed_state(record, &content.station)?;
    Ok((carry::origin(station, record)?, content))
}

fn departure_content(assets: &data::assets::Content) -> Content {
    Content {
        station: assets.scenes.explosion.clone(),
        flight: assets.scenes.zebes.clone(),
        landing: assets.ceres.graphics.standard.clone(),
    }
}

pub(crate) fn live_content(
    (image, assets): (&import::rom::Rom, &data::assets::Content),
    content: &game::production::played::Content,
    format: game::exact::save_files::Format,
    (hud, ordinary): (
        game::production::blackout::HudContent,
        scenes::blackout::OrdinaryHudInputs,
    ),
) -> Result<game::production::escape_departure::Content, Outcome> {
    use data::assets::countdown::shaft_opening;
    use game::production::{blackout, escape_departure};

    let figures = content.clock_figures.clone();
    let programs = content
        .graphics
        .as_deref()
        .ok_or_else(|| data_failure(None, "departure shaft raster programs"))?
        .shaft_raster;
    Ok(escape_departure::Content {
        shaft: blackout::Content {
            figures,
            graphics: crate::replay::cartridge::with_places(image)?
                .1
                .samus_graphics,
            format,
            standing: content.standing.clone(),
            hud: Some(hud),
            ordinary: Some(ordinary),
            scoped_supplies: None,
        },
        raster_opening: shaft_opening(programs),
        departure: departure_content(assets),
    })
}

#[cfg(test)]
mod tests;
