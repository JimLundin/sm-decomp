use super::played::{departure, explosion, landing_site};
use super::scene_mode;
use super::{
    AdmissionFault, ProductionFault, ProductionOutputs, Unsupported, blackout, save_files,
};
use crate::state::video::{DMA_CHANNELS, Video};
use data::assets::countdown::IndirectHdmaStart;
use rooms::NamedStart;
use scenes::zebes::content::SubtitleChoice;
use serde::{Deserialize, Serialize};
use session::mode::{ModeKind, SceneEnd};

#[derive(Clone, Debug, PartialEq, Eq)]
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
}

impl State {
    pub(super) fn validate(&self, content: &Content) -> Result<(), AdmissionFault> {
        match self {
            Self::Shaft(s) if s.blackout.hud.is_none() => {
                Err(AdmissionFault::Blackout(blackout::Fault::Hud))
            }
            Self::Shaft(s) => s
                .blackout
                .validate(&content.shaft)
                .map_err(AdmissionFault::Blackout),
            Self::Cinematics(c) => c
                .run
                .validate(&content.departure)
                .map_err(AdmissionFault::Departure),
        }
    }

    pub(super) const fn files(&self) -> &save_files::State {
        match self {
            Self::Shaft(s) => &s.blackout.owners.files,
            Self::Cinematics(c) => &c.files,
        }
    }

    pub(super) fn advance(
        &mut self,
        content: &Content,
        rules: departure::Rules,
        input: departure::Input,
    ) -> Result<ProductionOutputs, ProductionFault> {
        match self {
            Self::Shaft(shaft) => {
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
                    return Ok(ProductionOutputs::Blackout(Box::new(out)));
                };
                scene_mode::require(
                    ModeKind::Blackout,
                    SceneEnd::StationDispatched,
                    ModeKind::Station,
                )
                .ok_or(ProductionFault::Unsupported(Unsupported::Departure(
                    departure::Fault::Timing,
                )))?;
                let mut cinematic = shaft
                    .dispatch(&dispatch, rules.station.effects)
                    .map_err(|why| ProductionFault::Unsupported(Unsupported::Departure(why)))?;
                cinematic
                    .run
                    .validate(&content.departure)
                    .map_err(|why| ProductionFault::Unsupported(Unsupported::Departure(why)))?;
                let out = cinematic.advance(
                    &content.departure,
                    rules,
                    departure::Input::Scene(station),
                )?;
                *self = Self::Cinematics(Box::new(cinematic));
                Ok(out)
            }
            Self::Cinematics(c) => c.advance(&content.departure, rules, input),
        }
    }
}

impl Cinematics {
    fn advance(
        &mut self,
        content: &departure::Content,
        rules: departure::Rules,
        input: departure::Input,
    ) -> Result<ProductionOutputs, ProductionFault> {
        self.run
            .advance(content, rules, input)
            .map_err(|f| ProductionFault::Unsupported(Unsupported::Departure(f)))
    }
}

impl Shaft {
    fn dispatch(
        &mut self,
        receipt: &blackout::Dispatch,
        effects: effects::palette::Rules,
    ) -> Result<Cinematics, departure::Fault> {
        let run = &receipt.run;
        let destination = match run.destination {
            NamedStart::LandingSite => explosion::Destination::LandingSite,
            NamedStart::StationStart | NamedStart::Elsewhere => {
                return Err(departure::Fault::Station(explosion::Fault::State));
            }
        };
        let station = explosion::State::start(
            run.finished.0,
            receipt.health,
            destination,
            run.subtitles == SubtitleChoice::WithJapanese,
            super::played::zebes::Colours {
                palette: run.colours.clone(),
                effects: render::colour_effects::ColourEffectsState::all_free(effects.places),
            },
            receipt.oam,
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
        Ok(Cinematics {
            run: departure::Run::from_station(
                station,
                scenes::departure::DepartureState::dispatched(departure::entry_door(
                    self.entry_door,
                )),
                carry,
            ),
            files: Box::new(self.blackout.owners.files.clone()),
        })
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
