use super::{
    AdmissionFault, Bus, Context, FrameInput, Production, ProductionFault, RoomAdmission,
    SavedProduction, SceneFrame, SceneOutputs, StationTurn,
    played::{self, front_end, hud::EscapeHud},
    systems::{self, Admitted, ProgressScope},
};
use crate::content::{ImportFault, LoadFault, NewGameContent, PowerOnContent};
use data::assets::samus::looks;
use types::save_files::ControlBindings;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Journey {
    opening: Box<Context>,
    cartridge: NewGameContent,
    file: File,
}

struct Finished {
    file: File,
    outgoing: Production,
}

impl File {
    const fn leaving(self, outgoing: Production) -> Finished {
        Finished {
            file: self,
            outgoing,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum File {
    Opening,
    Flight,
    Station,
    Escape(Box<EscapeHud>),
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

    fn moved_to(self, next: Option<File>) -> Self {
        match next {
            Some(file) => Self { file, ..self },
            None => self,
        }
    }

    fn context(&self) -> Result<Box<Context>, AdmissionFault> {
        Ok(match &self.file {
            File::Opening => self.opening.clone(),
            File::Flight => self
                .opening
                .restore_flight_context(&self.cartridge.flight)?,
            File::Station => Box::new(self.cartridge.rooms.context()),
            File::Escape(hud) => self.opening.restore_escape_context(hud, &self.cartridge)?,
        })
    }

    pub(super) fn switch_look(
        &mut self,
        pack: Option<&looks::Pack>,
    ) -> Result<Option<RoomAdmission>, looks::Fault> {
        self.cartridge.rooms.switch_look(pack)?;
        Ok(match self.file {
            File::Station => Some(self.cartridge.rooms.clone()),
            File::Opening | File::Flight | File::Escape(_) => None,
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
        let journey = saved.restore_journey(self.journey.as_ref())?;
        let mut context = match journey
            .as_ref()
            .filter(|_| self.context.identity != saved.identity)
        {
            Some(run) => run.context()?,
            None => self.full_context(),
        };
        let admitted = Self::restore_admitted(saved, &mut context, self.selection())?;
        Ok(Self {
            journey,
            admitted,
            context,
        })
    }

    pub fn start(
        assets: &data::assets::Content,
        rules: front_end::OpeningRules,
    ) -> Result<Self, LoadFault> {
        data::cache::verify_base(assets).map_err(LoadFault::Base)?;
        Self::start_admitted(assets, rules, Self::fresh_files)
    }

    pub fn start_native(
        assets: &data::assets::Content,
        rules: front_end::OpeningRules,
        files: ::save_files::Cartridge,
    ) -> Result<Self, LoadFault> {
        data::cache::verify_base(assets).map_err(LoadFault::Base)?;
        Self::start_admitted(assets, rules, |format| {
            front_end::Cartridge::from_saved_state(format.rules().mount(files))
        })
    }

    fn fresh_files(format: &crate::exact::save_files::Format) -> front_end::Cartridge {
        front_end::Cartridge::power_on(format, &super::save_files::fresh_battery())
    }

    pub fn load(bytes: &canonical::CheckpointBytes) -> Result<Self, LoadFault> {
        let assets = data::cache::decode(bytes).map_err(LoadFault::Base)?;
        Self::start_admitted(
            &assets,
            front_end::OpeningRules::REFERENCE,
            Self::fresh_files,
        )
    }

    pub fn load_look(&mut self, bytes: &[u8]) -> Result<(), LoadFault> {
        let pack = data::cache::decode_look(bytes).map_err(LoadFault::Pack)?;
        self.switch_look(Some(&pack)).map_err(LoadFault::Look)
    }

    fn start_admitted(
        assets: &data::assets::Content,
        rules: front_end::OpeningRules,
        files: impl FnOnce(&crate::exact::save_files::Format) -> front_end::Cartridge,
    ) -> Result<Self, LoadFault> {
        let PowerOnContent {
            opening,
            continuation,
        } = PowerOnContent::load(assets).map_err(LoadFault::Content)?;
        let run = Self::start_files(files(&opening.format), opening, rules)
            .map_err(|fault| LoadFault::Content(ImportFault::Admission(fault)))?;
        Ok(Self {
            journey: Some(Journey {
                opening: run.full_context(),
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
        let borrowed = input;
        let phase = self.journey.as_ref().map(|run| &run.file);
        match (borrowed.scene, phase) {
            (Some(SceneFrame::SavedArrival(cut)), None) => self.start_saved_arrival(borrowed, cut),
            (Some(SceneFrame::Station { pad, passing }), Some(File::Station)) => {
                let file = self
                    .cartridge()
                    .and_then(front_end::Cartridge::started)
                    .ok_or(ProductionFault::WrongScope)?;
                let station = self.station_turn(pad, &file.profile.controls)?;
                let active_input = super::FrameInput {
                    scene: Some(SceneFrame::Played(super::RoomCut {
                        frame: played::Frame {
                            inputs: &station.inputs,
                            hud: station.hud,
                            passing,
                        },
                        language: Some(file.profile.settings.language),
                        pictures: played::RoomDisplay::Encode,
                    })),
                    ..borrowed
                };
                self.advance_active(active_input)
            }
            (Some(SceneFrame::Station { .. } | SceneFrame::SavedArrival(_)), _) => {
                Err(ProductionFault::WrongScope)
            }
            (_, Some(_)) if self.played().is_some() => Err(ProductionFault::WrongScope),
            _ => self.advance_active(borrowed),
        }
    }

    fn advance_appearance(
        &mut self,
        state: player::appearance::Appearance,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let update = systems::FrameWork::advance_appearance(
            state,
            self.context.content.appearance.as_deref(),
            &self.context.rules.appearance,
            input,
        )?;
        self.admitted = Admitted::Appearance(update.after);
        Ok(Bus {
            appearance: Some(update.outputs),
            ..Bus::default()
        })
    }

    fn advance_camera(
        &mut self,
        current: camera::Camera,
        input: FrameInput<'_>,
    ) -> Result<Bus, ProductionFault> {
        let next = systems::FrameWork::advance_camera(current, &self.context.rules.camera, input)?;
        self.admitted = Admitted::Camera(next);
        Ok(Bus::default())
    }

    fn advance_active(&mut self, input: FrameInput) -> Result<Bus, ProductionFault> {
        let Context { content, rules, .. } = self.context.as_ref();
        match self.admitted {
            Admitted::Escape(ref mut scope) => scope.advance(&self.context, input),
            Admitted::Scene(ref mut scope) => {
                let mut candidate = scope.clone();
                let bus = candidate.advance(&self.context, input)?;
                let previous = Admitted::Scene(std::mem::replace(scope, candidate));
                self.finish_selected(bus, previous)
            }
            Admitted::FrontEnd(ref mut scope) => {
                let mut candidate = scope.clone();
                let bus = candidate.advance(input, rules)?;
                let previous = Admitted::FrontEnd(std::mem::replace(scope, candidate));
                self.finish_selected(bus, previous)
            }
            Admitted::Played(ref mut scope) => {
                let mut candidate = scope.clone();
                let bus = candidate.advance(input)?;
                let previous = Admitted::Played(std::mem::replace(scope, candidate));
                self.finish_selected(bus, previous)
            }
            Admitted::Appearance(state) => self.advance_appearance(state, input),
            Admitted::Camera(state) => self.advance_camera(state, input),
            Admitted::Progress(ref mut state) => {
                ProgressScope::new(state, &rules.progress).advance(input)
            }
            Admitted::Composed {
                ref mut world,
                selection,
            } => {
                let mut candidate = world.clone();
                let bus = systems::FrameWork::systems(&mut candidate, content, rules)
                    .advance(selection, input)?;
                let world = std::mem::replace(world, candidate);
                let previous = Admitted::Composed { world, selection };
                self.finish_selected(bus, previous)
            }
        }
    }

    fn finish_selected(
        &mut self,
        mut bus: Bus,
        previous: systems::Admitted,
    ) -> Result<Bus, ProductionFault> {
        let journey = self.journey.take();
        let next = match &journey {
            Some(run) => self.finish_scene(run, bus.scene.as_ref()),
            None => Ok(None),
        };
        match next {
            Ok(finished) => {
                let file = finished.map(|landed| bus.take_finished(landed));
                self.journey = journey.map(|run| run.moved_to(file));
                Ok(bus)
            }
            Err(fault) => {
                self.journey = journey;
                self.admitted = previous;
                Err(fault)
            }
        }
    }

    fn check_new_file(&self) -> Result<(), ProductionFault> {
        let _ = self
            .cartridge()
            .and_then(front_end::Cartridge::new_file)
            .ok_or(ProductionFault::WrongScope)?;
        Ok(())
    }

    fn finish_scene(
        &mut self,
        journey: &Journey,
        scene: Option<&SceneOutputs>,
    ) -> Result<Option<Finished>, ProductionFault> {
        Ok(match scene {
            Some(SceneOutputs::FrontEnd(report)) => match &report.ceres_flight {
                Some(hand_on) => {
                    self.check_new_file()?;
                    let outgoing = self.clone();
                    self.enter_flight(hand_on, &journey.cartridge.flight)
                        .map_err(|_| ProductionFault::WrongScope)?;
                    Some(File::Flight.leaving(outgoing))
                }
                None => None,
            },
            Some(SceneOutputs::CeresFlight(report))
                if report.music.active == flow::modes::Mode::Arrival =>
            {
                let outgoing = self.clone();
                journey
                    .cartridge
                    .rooms
                    .after_flight(self)
                    .map_err(|_| ProductionFault::WrongScope)?;
                Some(File::Station.leaving(outgoing))
            }
            Some(SceneOutputs::Played(report)) => match &report.blackout {
                Some(_) => {
                    let outgoing = self.clone();
                    let hud = self
                        .start_shaft(&journey.cartridge.departure)
                        .map_err(|_| ProductionFault::WrongScope)?;
                    Some(File::Escape(Box::new(hud)).leaving(outgoing))
                }
                None => None,
            },
            _ => None,
        })
    }
}

impl Production {
    pub(super) fn station_turn(
        &self,
        pad: player::controls::ControllerSample,
        controls: &ControlBindings,
    ) -> Result<StationTurn, ProductionFault> {
        use super::played::HudFrame;
        use hud::CountdownRuns;
        let wrong = ProductionFault::WrongScope;
        let Some(snapshot) = self.room_snapshot() else {
            return Err(wrong);
        };
        let actions = pad
            .movement_actions(controls)
            .map_err(ProductionFault::UnrecognizedBinding)?;
        let buttons = hud::bound_item_controls(&pad, controls)
            .map_err(ProductionFault::UnrecognizedBinding)?;
        let clock = snapshot.clock;
        let progress = &snapshot.progress;
        let inputs = station_inputs(
            actions,
            played::frame::PhysicalControls {
                sample: pad,
                bindings: *controls,
            },
            clock,
            progress,
        )?;
        Ok(StationTurn {
            inputs,
            hud: HudFrame {
                buttons,
                stock_at_start: HudFrame::stock_at_start(progress),
                map_collected: HudFrame::map_collected(progress, snapshot.room.passage.room.area),
                countdown: CountdownRuns::MaintainCountdown,
            },
        })
    }
}

impl played::Inputs {
    pub(super) fn validate_physical_controls(&self) -> Result<(), played::Fault> {
        let Some(physical) = &self.physical else {
            return Ok(());
        };
        let actions = physical
            .sample
            .movement_actions(&physical.bindings)
            .map_err(played::Fault::ControlBinding)?;
        if actions.held != self.held || actions.pressed != self.pressed {
            return Err(played::Fault::ControlActions);
        }
        Ok(())
    }

    pub(super) fn commit_player_draw(
        &self,
        state: &mut player::State,
        movement: player::movement::Samus,
        report: &player::PlayerReport,
    ) -> Result<(), played::Fault> {
        match &self.physical {
            Some(physical) => state
                .played_controls(
                    movement,
                    report,
                    player::ControlDraw {
                        sample: physical.sample,
                        bindings: &physical.bindings,
                    },
                )
                .map_err(played::Fault::ControlBinding),
            None if report.outcome.is_some() => Err(played::Fault::MissingPhysicalControls),
            None => {
                state.played(movement, report, state.last_draw_jump);
                Ok(())
            }
        }
    }

    pub(super) fn commit_passage_draw(
        &self,
        state: &mut player::State,
        visit: play::JumpHistoryVisit,
    ) -> Result<(), played::Fault> {
        match &self.physical {
            Some(physical) => visit
                .draw_controls(state, physical.sample, &physical.bindings)
                .map_err(played::Fault::ControlBinding),
            None => match visit {
                play::JumpHistoryVisit::Offered => Err(played::Fault::MissingPhysicalControls),
                play::JumpHistoryVisit::Held => Ok(()),
            },
        }
    }
}

fn station_inputs(
    actions: player::controls::MovementActions,
    physical: played::frame::PhysicalControls,
    clock: played::frame::State,
    progress: &session::progress::Progress,
) -> Result<played::Inputs, ProductionFault> {
    let items = player::equipment::Equipment::from(progress.inventory.items_switched_on);
    Ok(played::Inputs {
        held: actions.held,
        pressed: actions.pressed,
        physical: Some(physical),
        parity: played::frame::parity(clock.finished_frames),
        items,
        suit: items.suit(),
        grapple: player::appearance::GrappleActivity::Dormant,
        activities: types::Set::default(),
        liquid: player::appearance::Liquid::NONE,
        charge: player::appearance::Charge::new(0).ok_or(ProductionFault::WrongScope)?,
        camera_frame: played::CameraFrame {
            time: camera::CameraTime::Running,
            lead_set: None,
        },
    })
}

impl Bus {
    fn take_finished(&mut self, Finished { file, outgoing }: Finished) -> File {
        self.outgoing = Some(outgoing);
        file
    }
}
