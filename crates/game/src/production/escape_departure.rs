//! The shaft's last room pass, its cartridge write and the two departing cinematics.

use super::played::{departure, explosion, landing_site};
use super::{
    AdmissionFault, ProductionFault, ProductionOutputs, Unsupported, blackout, save_files,
};
use crate::state::video::{DMA_CHANNELS, Video};
use data::assets::countdown::IndirectHdmaStart;
use serde::{Deserialize, Serialize};
use types::landing_load::Destination;
use types::zebes::SubtitleChoice;

/// Assets of the room, station, flight and receiving loader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    /// Timer drawing and cartridge format.
    pub shaft: blackout::Content,
    /// ROM table entries the active shaft channels latch as vblank ends.
    pub raster_opening: [Option<IndirectHdmaStart>; DMA_CHANNELS],
    /// Both cinematic owners and the loader's first graphics.
    pub departure: departure::Content,
}

/// Remaining room owners at the elevator.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Shaft {
    /// The scene, live room picture, profile and cartridge.
    pub blackout: blackout::State,
    /// Room placement retained until the loader opens its destination.
    pub room: departure::Room,
    /// The door she entered the room through, which the departure keeps from the dispatch.
    pub entry_door: Option<data::id::DoorwayId>,
    /// Active and saved maps and shadow tilemaps retained for the landing.
    pub landing: landing_site::State,
    /// Inventory and explored progress retained for the flight.
    pub progress: departure::Remembered,
}

/// The running cinematics retain the cartridge completed at the elevator.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Cinematics {
    /// Station, flight and receiving loader.
    pub run: departure::Run,
    files: Box<crate::production::save_files::State>,
}

/// The single selected continuation from the shaft to the Landing Site.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// The room, including its interrupted write and queued picture.
    Shaft(Box<Shaft>),
    /// The station has received dispatch.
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
                    .step(work, &content.shaft)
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
    /// Hands the shaft's owners to the station with the run the scene carries. The colours the
    /// blackout last published become the palette the colour effects write.
    fn dispatch(
        &mut self,
        receipt: &blackout::Dispatch,
        effects: world_palette_effects::Rules,
    ) -> Result<Cinematics, departure::Fault> {
        let run = &receipt.run;
        let destination = match run.destination {
            Destination::LandingSite => explosion::Destination::LandingSite,
            Destination::Elsewhere => {
                return Err(departure::Fault::Station(explosion::Fault::State));
            }
        };
        let station = explosion::State::start(
            run.finished.0,
            receipt.health,
            run.health.capacity.get(),
            destination,
            run.subtitles == SubtitleChoice::WithJapanese,
            super::played::zebes::Colours {
                palette: run.colours.clone(),
                // Residual for #1015: no owner before the station runs colour effects. The
                // setup's stop comes before the station's first advance, so these places are
                // never read.
                effects: types::colour_effects::ColourEffectsState::all_free(effects.places),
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
            run: departure::Run {
                scene: departure::Scene::Station(Box::new(station)),
                departure: types::departure::DepartureState::dispatched(departure::entry_door(
                    self.entry_door,
                )),
                carry,
            },
            files: Box::new(self.blackout.owners.files.clone()),
        })
    }
}

// The beam reloads the active tables at the end of the vertical interval. The
// shaft disables their output before they can transfer a scanline.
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
