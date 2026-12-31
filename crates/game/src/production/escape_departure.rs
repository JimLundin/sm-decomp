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

#[derive(Clone, Copy)]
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
                rules
                    .check_sprites(machine.video)
                    .map_err(AdmissionFault::Departure)?;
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
        machine: blackout::MachineWork<'_>,
        scope: Scope<'_>,
        input: departure::Input,
    ) -> Result<Output, ProductionFault> {
        match self {
            Self::Shaft(_) => self.advance_shaft(machine, &scope, input),
            Self::Cinematics(run) => run
                .advance(
                    Screen {
                        video: machine.video,
                        clock: machine.clock,
                    },
                    scope.departure(),
                    input,
                )
                .map_err(departure_fault),
            Self::Departure(_) | Self::Zebes(_) | Self::LandingSite(_) => {
                Err(ProductionFault::WrongScope)
            }
        }
    }

    fn advance_shaft(
        &mut self,
        machine: blackout::MachineWork<'_>,
        scope: &Scope<'_>,
        input: departure::Input,
    ) -> Result<Output, ProductionFault> {
        let Self::Shaft(shaft) = self else {
            return Err(ProductionFault::WrongScope);
        };
        let departure::Input::Shaft { work, station } = input else {
            return Err(ProductionFault::WrongScope);
        };
        let blackout::MachineWork {
            video,
            cartridge,
            clock,
        } = machine;
        let out = shaft.step_blackout(
            blackout::MachineWork {
                video,
                cartridge,
                clock,
            },
            work,
            scope,
        )?;
        let Some(dispatch) = out.dispatch else {
            return Ok(Output::Blackout(Box::new(out)));
        };
        let mut run = shaft.departing_run(&dispatch, video, scope)?;
        let outcome = run
            .advance(
                Screen { video, clock },
                scope.departure(),
                departure::Input::Scene(station),
            )
            .map_err(departure_fault)?;
        *self = Self::Cinematics(Box::new(run));
        Ok(outcome)
    }
}

impl Scope<'_> {
    const fn departure(&self) -> departure::Scope<'_> {
        departure::Scope {
            progress: self.progress,
            content: &self.content.departure,
            rules: self.rules,
        }
    }
}

const fn departure_fault(fault: departure::Fault) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::Departure(fault))
}

impl Shaft {
    fn departing_run(
        &self,
        dispatch: &blackout::Dispatch,
        video: &mut crate::state::video::Video,
        scope: &Scope<'_>,
    ) -> Result<departure::Run, ProductionFault> {
        video.publish_committed();
        let run = self
            .dispatch(dispatch, scope.rules.station.effects)
            .map_err(departure_fault)?;
        run.validate(Some(video), &scope.content.departure, scope.rules)
            .map_err(departure_fault)?;
        Ok(run)
    }

    fn step_blackout(
        &mut self,
        machine: blackout::MachineWork<'_>,
        work: blackout::Cut,
        scope: &Scope<'_>,
    ) -> Result<blackout::Output, ProductionFault> {
        self.blackout
            .step(
                machine,
                work,
                blackout::Supplied {
                    content: &scope.content.shaft,
                    supplies: scope.progress.inventory.supplies,
                },
            )
            .map_err(|f| ProductionFault::Unsupported(Unsupported::Blackout(f)))
    }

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
