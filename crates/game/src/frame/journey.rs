use super::{
    AdmissionFault, Bus, Context, FrameInput, Production, ProductionFault, RoomAdmission,
    SavedProduction, SceneFrame, SceneOutputs, StationTurn,
    played::{self, front_end},
    systems,
};
use crate::content::{ImportFault, LoadFault, NewGameContent, PowerOnContent};
use data::assets::samus::looks;
use std::path::Path;
use std::sync::Arc;
use types::save_files::ControlBindings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Journey {
    opening: Arc<Context>,
    cartridge: NewGameContent,
    file: File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum File {
    Opening,
    Flight,
    Station,
    Escape(Arc<Context>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SavedFile {
    opening: super::Identity,
    file: File,
}

impl Journey {
    pub(super) fn save(&self) -> SavedFile {
        SavedFile {
            opening: self.opening.identity,
            file: self.file.clone(),
        }
    }

    fn with_file(self, file: File) -> Self {
        Self { file, ..self }
    }

    fn context(&self) -> Result<Arc<Context>, AdmissionFault> {
        Ok(match &self.file {
            File::Opening => Arc::clone(&self.opening),
            File::Flight => self
                .opening
                .restore_flight_context(Arc::clone(&self.cartridge.flight))?,
            File::Station => Arc::new(self.cartridge.rooms.context()),
            File::Escape(escape) => Arc::clone(escape),
        })
    }

    pub(super) fn switch_look(
        &mut self,
        pack: Option<&looks::Pack>,
        context: &Arc<Context>,
    ) -> Result<Arc<Context>, looks::Fault> {
        self.cartridge.rooms.switch_look(pack)?;
        Ok(if matches!(self.file, File::Station) {
            Arc::new(self.cartridge.rooms.context())
        } else {
            Arc::clone(context)
        })
    }
}

impl SavedProduction {
    pub(super) const fn require_scoped(&self) -> Result<(), AdmissionFault> {
        match &self.file {
            Some(_) => Err(AdmissionFault::WrongScope),
            None => Ok(()),
        }
    }

    fn restore_journey(&self, live: Option<&Journey>) -> Result<Option<Journey>, AdmissionFault> {
        match (live, &self.file) {
            (Some(journey), Some(checkpoint)) => {
                checkpoint
                    .opening
                    .check_content(journey.opening.identity.content)?;
                checkpoint
                    .opening
                    .check_rules(journey.opening.identity.rules)?;
                Ok(Some(Journey {
                    file: checkpoint.file.clone(),
                    ..journey.clone()
                }))
            }
            (None, None) => Ok(None),
            _ => Err(AdmissionFault::WrongScope),
        }
    }
}

impl Production {
    pub fn restore_from(&self, saved: &SavedProduction) -> Result<Self, AdmissionFault> {
        let mut context = Arc::clone(&self.context);
        let journey = saved.restore_journey(self.journey.as_ref())?;
        if let Some(run) = &journey
            && context.identity != saved.identity
        {
            context = run.context()?;
        }
        Ok(Self {
            state: Self::restore_admitted(saved, &context, self.selection)?,
            selection: saved.selection,
            context,
            journey,
        })
    }

    pub fn start(
        assets: &data::assets::Content,
        rules: front_end::Rules,
    ) -> Result<Self, LoadFault> {
        data::cache::verify_base(assets).map_err(LoadFault::Base)?;
        Self::start_admitted(assets, rules)
    }

    pub fn load(file: &Path, look: Option<&Path>) -> Result<Self, LoadFault> {
        let assets = data::cache::load(file).map_err(LoadFault::Base)?;
        let mut run = Self::start_admitted(&assets, front_end::Rules::REFERENCE)?;
        if let Some(path) = look {
            let pack = data::cache::load_look(path).map_err(LoadFault::Pack)?;
            run.switch_look(Some(&pack)).map_err(LoadFault::Look)?;
        }
        Ok(run)
    }

    fn start_admitted(
        assets: &data::assets::Content,
        rules: front_end::Rules,
    ) -> Result<Self, LoadFault> {
        let PowerOnContent {
            opening,
            continuation,
        } = PowerOnContent::load(assets).map_err(LoadFault::Content)?;
        let run = Self::power_on(&super::save_files::fresh_battery(), opening, rules)
            .map_err(|fault| LoadFault::Content(ImportFault::Admission(fault)))?;
        Ok(Self {
            journey: Some(Journey {
                opening: Arc::clone(&run.context),
                cartridge: continuation,
                file: File::Opening,
            }),
            ..run
        })
    }

    #[must_use]
    pub fn station(&self) -> Option<&RoomAdmission> {
        let journey = self.journey.as_ref()?;
        Some(&journey.cartridge.rooms)
    }

    pub fn advance(&mut self, input: FrameInput<'_>) -> Result<Bus, ProductionFault> {
        let borrowed = input.borrowed;
        let phase = self.journey.as_ref().map(|run| &run.file);
        match (borrowed.scene, phase) {
            (Some(SceneFrame::SavedArrival(cut)), None) => self.start_saved_arrival(borrowed, cut),
            (Some(SceneFrame::Station { pad, passing }), Some(File::Station)) => {
                let file = self
                    .state
                    .cartridge
                    .as_deref()
                    .and_then(front_end::Cartridge::started)
                    .ok_or(ProductionFault::WrongScope)?;
                let station = self.station_turn(pad, &file.profile.controls)?;
                let active_input = super::Borrowed {
                    scene: Some(SceneFrame::Played(super::RoomCut {
                        frame: played::Frame {
                            inputs: &station.inputs,
                            hud: &station.hud,
                            passing,
                        },
                        language: Some(file.profile.settings.language),
                        pictures: played::PictureSinks::ENCODE,
                    })),
                    ..borrowed
                };
                self.advance_active(active_input)
            }
            (Some(SceneFrame::Station { .. } | SceneFrame::SavedArrival(_)), _) => {
                Err(ProductionFault::WrongScope)
            }
            (_, Some(_)) if matches!(self.state.mode, Some(crate::ModeState::Played(_))) => {
                Err(ProductionFault::WrongScope)
            }
            _ => self.advance_active(borrowed),
        }
    }

    fn advance_active(&mut self, active_input: super::Borrowed) -> Result<Bus, ProductionFault> {
        let mut candidate = self.clone();
        let Context { content, rules, .. } = self.context.as_ref();
        let bus = systems::FrameWork::systems(&mut candidate.state, content, rules)
            .advance(self.selection, active_input)?;
        let outgoing = candidate.finish_scene(bus.scene.as_ref())?;
        self.commit(candidate);
        Ok(Bus {
            outgoing: outgoing.or(bus.outgoing),
            ..bus
        })
    }

    fn finish_scene(
        &mut self,
        scene: Option<&SceneOutputs>,
    ) -> Result<Option<Self>, ProductionFault> {
        let Some(journey) = self.journey.take() else {
            return Ok(None);
        };
        let Finished {
            journey: next,
            outgoing,
        } = match scene {
            Some(SceneOutputs::FrontEnd(report)) if let Some(hand_on) = &report.ceres_flight => {
                self.begin_flight(journey, hand_on)?
            }
            Some(SceneOutputs::CeresFlight(report))
                if report.music.active == flow::modes::Mode::Arrival =>
            {
                self.arrive_from_flight(journey)?
            }
            Some(SceneOutputs::Played(report)) if report.blackout.is_some() => {
                self.begin_escape(journey)?
            }
            _ => Finished {
                journey,
                outgoing: None,
            },
        };
        self.journey = Some(next);
        Ok(outgoing)
    }

    fn begin_flight(
        &mut self,
        journey: Journey,
        hand_on: &flow::modes::HandOn<()>,
    ) -> Result<Finished, ProductionFault> {
        let wrong = ProductionFault::WrongScope;
        let _ = self
            .state
            .cartridge
            .as_deref()
            .and_then(front_end::Cartridge::new_file)
            .ok_or(wrong)?;
        let outgoing = self.clone();
        self.enter_flight(hand_on, Arc::clone(&journey.cartridge.flight))
            .map_err(|_| wrong)?;
        Ok(Finished::handed_over(
            journey.with_file(File::Flight),
            outgoing,
        ))
    }

    fn arrive_from_flight(&mut self, journey: Journey) -> Result<Finished, ProductionFault> {
        let outgoing = self.clone();
        journey
            .cartridge
            .rooms
            .after_flight(self)
            .map_err(|_| ProductionFault::WrongScope)?;
        Ok(Finished::handed_over(
            journey.with_file(File::Station),
            outgoing,
        ))
    }

    fn begin_escape(&mut self, journey: Journey) -> Result<Finished, ProductionFault> {
        let outgoing = self.clone();
        self.enter_shaft(&journey.cartridge.departure)
            .map_err(|_| ProductionFault::WrongScope)?;
        Ok(Finished::handed_over(
            journey.with_file(File::Escape(Arc::clone(&self.context))),
            outgoing,
        ))
    }
}

struct Finished {
    journey: Journey,
    outgoing: Option<Production>,
}

impl Finished {
    const fn handed_over(journey: Journey, outgoing: Production) -> Self {
        Self {
            journey,
            outgoing: Some(outgoing),
        }
    }
}

impl Production {
    pub(super) fn station_turn(
        &self,
        pad: player::controls::ControllerSample,
        controls: &ControlBindings,
    ) -> Result<StationTurn, ProductionFault> {
        use super::played::{CameraFrame, HudFrame};
        use hud::CountdownRuns;
        let wrong = ProductionFault::WrongScope;
        let Some(crate::ModeState::Played(room)) = self.state.mode.as_ref() else {
            return Err(wrong);
        };
        let actions = pad
            .movement_actions(controls)
            .map_err(ProductionFault::UnrecognizedBinding)?;
        let buttons = hud::bound_item_controls(&pad, controls)
            .map_err(ProductionFault::UnrecognizedBinding)?;
        let clock = self.state.frame_clock.ok_or(wrong)?;
        let progress = self.state.progress.as_ref().ok_or(wrong)?;
        let items = player::equipment::Equipment::from(progress.inventory.items_switched_on);
        let inputs = played::Inputs {
            held: actions.held,
            pressed: actions.pressed,
            parity: played::frame::parity(clock.finished_frames),
            items,
            suit: items.suit(),
            grapple: player::appearance::GrappleActivity::Dormant,
            activities: types::Set::default(),
            liquid: player::appearance::Liquid::NONE,
            charge: player::appearance::Charge::new(0).ok_or(wrong)?,
            camera_frame: CameraFrame {
                time: camera::CameraTime::Running,
                lead_set: None,
            },
        };
        let (stock_at_start, map_collected) = HudFrame::supplies(progress, room.passage.room.area);
        Ok(StationTurn {
            inputs,
            hud: HudFrame {
                buttons,
                stock_at_start,
                map_collected,
                countdown: CountdownRuns::MaintainCountdown,
            },
        })
    }
}
