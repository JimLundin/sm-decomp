use super::played::frame::Screen;
use super::played::{departure, explosion, landing_site, zebes};
use super::{AdmissionFault, ProductionFault, Unsupported, blackout};
use flow::modes::{Mode, ModeEnd, hand_on};
use serde::{Deserialize, Serialize};
use session::progress::Progress;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub shaft: blackout::Content,
    pub departure: departure::Content,
}

pub struct Scope<'a> {
    pub progress: &'a Progress,
    pub content: &'a Content,
    pub rules: departure::Rules,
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
    Zebes(Box<zebes::State>),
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
        machine: blackout::MachineView<'_>,
        content: &Content,
        rules: departure::Rules,
    ) -> Result<(), AdmissionFault> {
        match self {
            Self::Shaft(s) => {
                let _ = s
                    .blackout
                    .hud
                    .as_ref()
                    .ok_or(AdmissionFault::Blackout(blackout::Fault::Hud))?;
                s.blackout
                    .validate(machine, &content.shaft)
                    .map_err(AdmissionFault::Blackout)?;
                rules.check_capacity().map_err(AdmissionFault::Departure)
            }
            Self::Cinematics(run) => run
                .validate(machine.video, &content.departure, rules)
                .map_err(AdmissionFault::Departure),
            Self::Departure(_) | Self::Zebes(_) | Self::LandingSite(_) => {
                Err(AdmissionFault::WrongScope)
            }
        }
    }

    pub(super) fn advance(
        &mut self,
        blackout::MachineWork {
            video,
            cartridge,
            clock,
        }: blackout::MachineWork<'_>,
        Scope {
            progress,
            content,
            rules,
        }: Scope<'_>,
        input: departure::Input,
    ) -> Result<Output, ProductionFault> {
        let departure_scope = departure::Scope {
            progress,
            content: &content.departure,
            rules,
        };
        let departure_fault = |fault| ProductionFault::Unsupported(Unsupported::Departure(fault));
        let shaft = match self {
            Self::Shaft(shaft) => Ok(shaft),
            Self::Cinematics(run) => {
                return run
                    .advance(Screen { video, clock }, departure_scope, input)
                    .map_err(departure_fault);
            }
            Self::Departure(_) | Self::Zebes(_) | Self::LandingSite(_) => {
                Err(ProductionFault::WrongScope)
            }
        }?;
        let departure::Input::Shaft { work, station } = input else {
            return Err(ProductionFault::WrongScope);
        };
        let out = shaft
            .blackout
            .step(
                blackout::MachineWork {
                    video,
                    cartridge,
                    clock,
                },
                work,
                blackout::Supplied {
                    content: &content.shaft,
                    supplies: progress.inventory.supplies,
                },
            )
            .map_err(|f| ProductionFault::Unsupported(Unsupported::Blackout(f)))?;
        let Some(dispatch) = out.dispatch else {
            return Ok(Output::Blackout(Box::new(out)));
        };
        video.published = video.committed;
        let mut run = shaft
            .dispatch(&dispatch, rules.station.effects)
            .map_err(departure_fault)?;
        run.validate(Some(video), &content.departure, rules)
            .map_err(departure_fault)?;
        let outcome = run
            .advance(
                Screen { video, clock },
                departure_scope,
                departure::Input::Scene(station),
            )
            .map_err(departure_fault)?;
        *self = Self::Cinematics(Box::new(run));
        Ok(outcome)
    }
}

impl Shaft {
    fn dispatch(
        &self,
        receipt: &blackout::Dispatch,
        effects: effects::palette::Rules,
    ) -> Result<departure::Run, departure::Fault> {
        let run = &receipt.run;
        let entry = scenes::explosion::HandOn {
            health: receipt.health,
            subtitles: run.subtitles,
            palette: Box::new(receipt.colours.clone()),
            sprites: receipt.oam,
            destination: run.destination,
        };
        let next_entry = hand_on(Mode::Blackout, ModeEnd::StationDispatched, entry)
            .ok_or(departure::Fault::Timing)?
            .entry;
        let model = next_entry
            .admit(effects.places)
            .map_err(|_| departure::Fault::Station(explosion::Fault::State))?;
        let station = explosion::State { model };
        let carry = departure::Carry {
            room: self.room.clone(),
            landing: self.landing.clone(),
        };
        Ok(departure::Run::from_station(
            station,
            flow::modes::DepartureState::dispatched(self.entry_door),
            carry,
        ))
    }
}
