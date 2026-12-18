use super::played::{departure, explosion, landing_site, zebes};
use super::{AdmissionFault, ProductionFault, Unsupported, blackout, save_files};
use crate::state::video::{DMA_CHANNELS, Video};
use data::assets::countdown::IndirectHdmaStart;
use flow::modes::{Mode, ModeEnd, hand_on};
use rooms::NamedStart;
use serde::{Deserialize, Serialize};

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub shaft: blackout::Content,
    pub raster_opening: [Option<IndirectHdmaStart>; DMA_CHANNELS],
    pub departure: departure::Content,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Shaft {
    pub blackout: blackout::State,
    pub room: departure::Room,
    pub entry_door: Option<types::DoorwayId>,
    pub landing: landing_site::State,
    pub progress: session::progress::Progress,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Cinematics {
    pub run: departure::Run,
    files: Box<crate::production::save_files::State>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Shaft(Box<Shaft>),
    Cinematics(Box<Cinematics>),
    Departure(Box<departure::Run>),
    Zebes(Box<zebes::Alone>),
    LandingSite(Box<landing_site::Run>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    Blackout(Box<blackout::Output>),
    Explosion(Box<explosion::Output>),
    Zebes(Box<zebes::Output>),
    LandingSite,
}

impl State {
    pub(super) fn validate(&self, content: &Content) -> Result<(), AdmissionFault> {
        match self {
            Self::Shaft(s) => {
                s.blackout
                    .hud
                    .as_ref()
                    .ok_or(AdmissionFault::Blackout(blackout::Fault::Hud))?;
                s.blackout
                    .validate(&content.shaft)
                    .map_err(AdmissionFault::Blackout)
            }
            Self::Cinematics(c) => c
                .run
                .validate(&content.departure)
                .map_err(AdmissionFault::Departure),
            Self::Departure(_) | Self::Zebes(_) | Self::LandingSite(_) => {
                Err(AdmissionFault::WrongScope)
            }
        }
    }

    pub(super) const fn files(&self) -> Option<&save_files::State> {
        if let Self::Shaft(shaft) = self {
            Some(&shaft.blackout.owners.files)
        } else if let Self::Cinematics(cinematic) = self {
            Some(&cinematic.files)
        } else {
            None
        }
    }

    pub(super) fn advance(
        &mut self,
        content: &Content,
        rules: departure::Rules,
        input: departure::Input,
    ) -> Result<Output, ProductionFault> {
        let departure_fault = |fault| ProductionFault::Unsupported(Unsupported::Departure(fault));
        let shaft = match self {
            Self::Shaft(shaft) => shaft,
            Self::Cinematics(cinematic) => {
                return cinematic
                    .run
                    .advance(&content.departure, rules, input)
                    .map_err(departure_fault);
            }
            Self::Departure(_) | Self::Zebes(_) | Self::LandingSite(_) => {
                return Err(ProductionFault::WrongScope);
            }
        };
        let departure::Input::Shaft { work, station } = input else {
            return Err(ProductionFault::WrongScope);
        };
        let out = shaft
            .blackout
            .step(work, &content.shaft, shaft.progress.inventory.supplies)
            .map_err(|f| ProductionFault::Unsupported(Unsupported::Blackout(f)))?;
        if out
            .requests
            .contains(&blackout::Request::DisableShaftInterrupts)
        {
            restart_indirect_hdma(&mut shaft.blackout.video, &content.raster_opening)
                .map_err(|why| ProductionFault::Unsupported(Unsupported::Blackout(why)))?;
        }
        let Some(dispatch) = out.dispatch else {
            return Ok(Output::Blackout(Box::new(out)));
        };
        let mut cinematic = shaft
            .dispatch(&dispatch, &content.departure, rules.station.effects)
            .map_err(departure_fault)?;
        let out = cinematic
            .run
            .advance(&content.departure, rules, departure::Input::Scene(station))
            .map_err(departure_fault)?;
        *self = Self::Cinematics(Box::new(cinematic));
        Ok(out)
    }
}

impl Shaft {
    fn dispatch(
        &mut self,
        receipt: &blackout::Dispatch,
        content: &departure::Content,
        effects: effects::palette::Rules,
    ) -> Result<Cinematics, departure::Fault> {
        let run = &receipt.run;
        let entry = scenes::explosion::HandOn {
            finished: run.finished,
            health: receipt.health,
            subtitles: run.subtitles,
            palette: Box::new(run.colours.clone()),
            sprites: receipt.oam,
            destination: run.destination,
        };
        let entry = hand_on(Mode::Blackout, ModeEnd::StationDispatched, entry)
            .ok_or(departure::Fault::Timing)?
            .entry;
        if entry.destination != NamedStart::LandingSite {
            return Err(departure::Fault::Station(explosion::Fault::State));
        }
        let station = explosion::State::start(
            zebes::SceneSeed {
                finished: entry.finished.0,
                health: entry.health,
                subtitles: entry.subtitles,
                colours: zebes::Colours {
                    palette: *entry.palette,
                    effects: render::colour_effects::ColourEffectsState::all_free(effects.places),
                },
                oam: entry.sprites,
            },
            entry.destination,
        );
        let video = std::mem::take(&mut self.blackout.video);
        let carry = departure::Carry {
            room: self.room.clone(),
            landing: self.landing.clone(),
            progress: self.progress.clone(),
            publication: video.committed,
            video: *video,
            random: self.blackout.owners.random.number.0,
        };
        let run = departure::Run::from_station(
            station,
            flow::modes::DepartureState::dispatched(self.entry_door),
            carry,
        );
        let files = Box::new(self.blackout.owners.files.clone());
        run.validate(content)?;
        Ok(Cinematics { run, files })
    }
}

fn restart_indirect_hdma(
    video: &mut Video,
    opening: &[Option<IndirectHdmaStart>; DMA_CHANNELS],
) -> Result<(), blackout::Fault> {
    for (channel, header) in video.dma.iter_mut().zip(opening) {
        if let Some(header) = header
            && !channel.restart_indirect_hdma(*header)
        {
            return Err(blackout::Fault::Picture);
        }
    }
    Ok(())
}
