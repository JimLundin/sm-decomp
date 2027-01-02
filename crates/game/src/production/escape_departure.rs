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

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Journey {
    Shaft(Box<Shaft>),
    Cinematics(Box<departure::Run>),
}

struct Turn {
    output: Output,
    next: Option<Box<departure::Run>>,
}

impl Journey {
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
                    .map_err(AdmissionFault::Blackout)
            }
            Self::Cinematics(run) => run
                .validate(machine.video, &content.departure, rules)
                .map_err(AdmissionFault::Departure),
        }
    }

    pub(super) fn advance(
        &mut self,
        machine: blackout::MachineWork<'_>,
        scope: Scope<'_>,
        input: departure::Input,
    ) -> Result<Output, ProductionFault> {
        let Turn { output, next } = match self {
            Self::Shaft(shaft) => Self::advance_shaft(shaft, machine, &scope, input)?,
            Self::Cinematics(run) => run
                .advance(
                    Screen {
                        video: machine.video,
                        clock: machine.clock,
                    },
                    scope.departure(),
                    input,
                )
                .map(|output| Turn { output, next: None })
                .map_err(departure_fault)?,
        };
        if let Some(run) = next {
            *self = Self::Cinematics(run);
        }
        Ok(output)
    }

    fn advance_shaft(
        shaft: &mut Shaft,
        machine: blackout::MachineWork<'_>,
        scope: &Scope<'_>,
        input: departure::Input,
    ) -> Result<Turn, ProductionFault> {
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
            return Ok(Turn {
                output: Output::Blackout(Box::new(out)),
                next: None,
            });
        };
        let mut run = shaft.departing_run(&dispatch, video, scope)?;
        let outcome = run
            .advance(
                Screen { video, clock },
                scope.departure(),
                departure::Input::Scene(station),
            )
            .map_err(departure_fault)?;
        Ok(Turn {
            output: outcome,
            next: Some(Box::new(run)),
        })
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
            .dispatch(dispatch, scope.rules.effects)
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
            sprites: receipt.sprites.clone(),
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
