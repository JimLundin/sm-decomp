use super::played::{departure, explosion, front_end::Cartridge, landing_site, zebes};
use super::{AdmissionFault, ProductionFault, Unsupported, blackout};
use crate::state::video::{DMA_CHANNELS, Video};
use data::assets::countdown::IndirectHdmaStart;
use flow::modes::{Mode, ModeEnd, hand_on};
use rooms::NamedStart;
use serde::{Deserialize, Serialize};
use session::progress::Progress;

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
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Shaft(Box<Shaft>),
    Cinematics(Box<departure::Run>),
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
    pub(super) fn validate(
        &self,
        (video, cartridge): (Option<&Video>, &Cartridge),
        content: &Content,
    ) -> Result<(), AdmissionFault> {
        match self {
            Self::Shaft(s) => {
                s.blackout
                    .hud
                    .as_ref()
                    .ok_or(AdmissionFault::Blackout(blackout::Fault::Hud))?;
                s.blackout
                    .validate((video, cartridge), &content.shaft)
                    .map_err(AdmissionFault::Blackout)
            }
            Self::Cinematics(run) => run
                .validate(video, &content.departure)
                .map_err(AdmissionFault::Departure),
            Self::Departure(_) | Self::Zebes(_) | Self::LandingSite(_) => {
                Err(AdmissionFault::WrongScope)
            }
        }
    }

    pub(super) fn advance(
        &mut self,
        (video, cartridge): (&mut Video, &mut Cartridge),
        (progress, content, rules): (&Progress, &Content, departure::Rules),
        input: departure::Input,
    ) -> Result<Output, ProductionFault> {
        let departure_fault = |fault| ProductionFault::Unsupported(Unsupported::Departure(fault));
        let shaft = match self {
            Self::Shaft(shaft) => shaft,
            Self::Cinematics(run) => {
                return run
                    .advance((video, progress, &content.departure), rules, input)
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
            .step(
                (video, cartridge),
                work,
                (&content.shaft, progress.inventory.supplies),
            )
            .map_err(|f| ProductionFault::Unsupported(Unsupported::Blackout(f)))?;
        if out
            .requests
            .contains(&blackout::Request::DisableShaftInterrupts)
        {
            crate::exact::encode::dma::restart_indirect(video, &content.raster_opening)
                .ok_or(blackout::Fault::Picture)
                .map_err(|why| ProductionFault::Unsupported(Unsupported::Blackout(why)))?;
        }
        let Some(dispatch) = out.dispatch else {
            return Ok(Output::Blackout(Box::new(out)));
        };
        video.published = video.committed;
        let mut run = shaft
            .dispatch(
                (video, &content.departure),
                &dispatch,
                rules.station.effects,
            )
            .map_err(departure_fault)?;
        let out = run
            .advance(
                (video, progress, &content.departure),
                rules,
                departure::Input::Scene(station),
            )
            .map_err(departure_fault)?;
        *self = Self::Cinematics(Box::new(run));
        Ok(out)
    }
}

impl Shaft {
    fn dispatch(
        &self,
        (video, content): (&Video, &departure::Content),
        receipt: &blackout::Dispatch,
        effects: effects::palette::Rules,
    ) -> Result<departure::Run, departure::Fault> {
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
        let carry = departure::Carry {
            room: self.room.clone(),
            landing: self.landing.clone(),
            random: self.blackout.owners.random.number.0,
        };
        let run = departure::Run::from_station(
            station,
            flow::modes::DepartureState::dispatched(self.entry_door),
            carry,
        );
        run.validate(Some(video), content)?;
        Ok(run)
    }
}
