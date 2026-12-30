use super::played::room_video::RoomVideo;
use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    Rules, SavedProduction, SceneContent, played, systems,
};
use crate::production::blackout::{self, Blank, LiveRoom, StandingFrame};
use crate::production::played::station::ActorFault;
use data::assets::samus::looks;
use flow::modes::OpeningMusicState;
use played::front_end;
use scenes::blackout::{FinishedPasses, RoomName, StatusBarFrames, StatusBarStock};
use session::progress::Progress;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomSnapshot {
    pub room: played::State,
    pub video: Box<RoomVideo>,
    pub cartridge: Option<Box<front_end::Cartridge>>,
    pub clock: played::frame::State,
    pub progress: Progress,
}

impl RoomSnapshot {
    fn into_world(self) -> crate::State<OpeningMusicState> {
        crate::State {
            mode: Some(crate::ModeState::Played(Box::new(self.room))),
            video: Some(crate::VideoState::Room(self.video)),
            cartridge: self.cartridge,
            frame_clock: Some(self.clock),
            progress: Some(self.progress),
            ..crate::State::default()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RoomCut<'a> {
    pub frame: played::Frame<'a>,
    pub pictures: played::PictureSinks,
    pub language: Option<types::options::Language>,
}

pub struct SeededArrival<'seed> {
    pub arrival: super::flight_admission::ArrivalCarry,
    pub light: render::light::ScreenLight,
    pub colours: render::Palettes,
    pub displayed: &'seed render::Palette,
    pub clock: played::frame::State,
}

impl<'a> From<played::Frame<'a>> for RoomCut<'a> {
    fn from(frame: played::Frame<'a>) -> Self {
        Self {
            frame,
            pictures: played::PictureSinks::ENCODE,
            language: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomOutput {
    pub room: played::Outputs,
    pub blackout: Option<Blank>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomAdmission {
    content: Arc<played::Content>,
    rules: Arc<played::Rules>,
    identity: Identity,
}

impl Production {
    pub fn switch_look(&mut self, pack: Option<&looks::Pack>) -> Result<(), looks::Fault> {
        match &mut self.journey {
            Some(journey) => {
                self.context = journey.switch_look(pack, &self.context)?;
                Ok(())
            }
            None => switch_context_look(&mut self.context, pack),
        }
    }
}

fn switch_context_look(
    shared: &mut Arc<Context>,
    pack: Option<&looks::Pack>,
) -> Result<(), looks::Fault> {
    let content = &mut Arc::make_mut(shared).content;
    let appearance = match (&mut content.appearance, &mut content.scene) {
        (Some(clips), None) => Ok(clips.as_mut()),
        (None, Some(SceneContent::Played(room))) => Ok(&mut Arc::make_mut(room).appearance),
        _ => Err(looks::Fault::NoAppearance),
    }?;
    appearance.switch_look(pack)
}

impl RoomAdmission {
    pub(super) fn switch_look(&mut self, pack: Option<&looks::Pack>) -> Result<(), looks::Fault> {
        let mut appearance = self.content.appearance.clone();
        appearance.switch_look(pack)?;
        Arc::make_mut(&mut self.content).appearance = appearance;
        Ok(())
    }

    pub fn new(content: played::Content, rules: played::Rules) -> Result<Self, AdmissionFault> {
        let shared_content = Arc::new(content);
        let shared_rules = Arc::new(rules);
        let identity = Identity::new(
            &context_content(Arc::clone(&shared_content)),
            &context_rules(Arc::clone(&shared_rules)),
        )?;
        Ok(Self {
            content: shared_content,
            rules: shared_rules,
            identity,
        })
    }

    #[must_use]
    pub fn content(&self) -> &played::Content {
        &self.content
    }

    #[must_use]
    pub fn rules(&self) -> &played::Rules {
        &self.rules
    }

    pub fn admit(&self, snapshot: RoomSnapshot) -> Result<Production, AdmissionFault> {
        Production::admit_known_scene(snapshot.into_world(), self.context())
    }

    pub fn seed_arrival(
        &self,
        SeededArrival {
            arrival,
            light,
            colours,
            displayed,
            mut clock,
        }: SeededArrival<'_>,
    ) -> Result<Production, AdmissionFault> {
        let played::start::StartedRoom { room, mut video } = played::State::new_game(
            &self.content,
            played::start::NewGame {
                arrival,
                brightness: light,
            },
            colours,
            &mut clock,
        )
        .map_err(AdmissionFault::Played)?;
        video.video.batch.stage_palette(displayed);
        video.video.upload_cgram();
        crate::exact::light::write(&mut video.video.batch.registers, light);
        video.video.commit_registers();
        video.record_published_light(light);
        self.admit(RoomSnapshot {
            room,
            video: Box::new(video),
            cartridge: None,
            clock,
            progress: Progress::default(),
        })
    }

    pub fn after_flight(&self, flight: &mut Production) -> Result<(), AdmissionFault> {
        use crate::VideoState;
        let Some(SceneContent::CeresFlight(content)) = &flight.context.content.scene else {
            return Err(AdmissionFault::WrongScope);
        };
        let state = flight.flight().ok_or(AdmissionFault::WrongScope)?;
        let played::flight::Stage::Arrival(brightness) = state.journey.stage else {
            return Err(AdmissionFault::WrongScope);
        };
        systems::check_scope(flight.selection, systems::scene_selection())?;
        same_format(content.format(), &self.content.cartridge_format)?;
        let outgoing = flight.video().ok_or(AdmissionFault::WrongScope)?;
        let colours = render::Palettes {
            current: crate::exact::encode::colours::read_palette(&outgoing.memory.cgram)
                .ok_or(AdmissionFault::WrongScope)?,
            target: state.goal.colours(),
        };
        let mut clock = flight.state.frame_clock.ok_or(AdmissionFault::WrongScope)?;
        let played::start::StartedRoom { room, mut video } = played::State::new_game(
            &self.content,
            played::start::NewGame {
                arrival: state.arrival,
                brightness,
            },
            colours,
            &mut clock,
        )
        .map_err(AdmissionFault::Played)?;
        let mut world = flight.state.clone();
        let platform = world
            .video
            .take()
            .and_then(VideoState::into_platform)
            .ok_or(AdmissionFault::WrongScope)?;
        video.install_arrival_image(platform, brightness);
        world.arrived(room, video, clock);
        let next = self.admit_arrived(world, flight)?;
        flight.commit(next);
        Ok(())
    }

    fn admit_arrived(
        &self,
        world: Box<crate::State<OpeningMusicState>>,
        flight: &Production,
    ) -> Result<Production, AdmissionFault> {
        let scene_content = Content {
            scene: Some(SceneContent::Played(Arc::clone(&self.content))),
            ..flight.context.content.clone()
        };
        let rules = Rules {
            ceres_flight: None,
            played: Some(Arc::clone(&self.rules)),
            ..flight.context.rules.clone()
        };
        Production::admit(world, flight.selection, scene_content, rules)
    }

    pub fn into_room(production: Production) -> Result<RoomSnapshot, AdmissionFault> {
        room_snapshot(*production.state)
    }

    pub(super) fn context(&self) -> Context {
        Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(Arc::clone(&self.rules)),
            identity: self.identity,
        }
    }

    pub fn save(&self, snapshot: &RoomSnapshot) -> Result<SavedProduction, canonical::EncodeError> {
        SavedProduction::for_scene(&snapshot.clone().into_world(), self.identity)
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<RoomSnapshot, AdmissionFault> {
        saved.require_scoped()?;
        let world =
            Production::restore_admitted(saved, &self.context(), systems::scene_selection())?;
        room_snapshot(*world)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ShaftAdmissionFault {
    Scope,
    Cartridge,
    Placement,
    Shadows,
    Transfer(super::blackout::TransferFault),
    Admission(AdmissionFault),
}

impl Production {
    pub fn enter_shaft(
        &mut self,
        departure: &played::departure::Content,
    ) -> Result<(), ShaftAdmissionFault> {
        use super::escape_departure::{self, Shaft};
        use crate::{ModeState, VideoState};

        systems::check_scope(self.selection, systems::scene_selection())
            .map_err(|_| ShaftAdmissionFault::Scope)?;
        let mut world = self.state.as_ref().clone();
        let Some(ModeState::Played(mut room)) = world.mode.take() else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let Some(VideoState::Room(mut video)) = world.video.take() else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let Some(_) = world.frame_clock else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let progress = world.progress.as_ref().ok_or(ShaftAdmissionFault::Scope)?;
        let cartridge = world
            .cartridge
            .as_deref()
            .ok_or(ShaftAdmissionFault::Cartridge)?;
        let played::departure::DepartureRoom {
            room: placement,
            entered_through: entry_door,
            area,
            maps,
        } = cartridge
            .started()
            .and_then(|selected| room.departure_room(selected, progress))
            .filter(|leaving| leaving.area == played::landing_site::Area::Ceres)
            .ok_or(ShaftAdmissionFault::Placement)?;
        let shadows = room
            .departure_shadows(&video)
            .ok_or(ShaftAdmissionFault::Shadows)?;
        let live = room.blackout.take().ok_or(ShaftAdmissionFault::Scope)?;
        let Some(SceneContent::Played(assets)) = &self.context.content.scene else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let rules = self
            .context
            .rules
            .played
            .as_ref()
            .ok_or(ShaftAdmissionFault::Scope)?;
        let hud = room.locked_hud();
        let pictures = room.locked_hud_content(assets, rules, progress);
        let content = super::escape_departure::Content {
            shaft: super::blackout::Content {
                figures: assets.clock_figures.clone(),
                format: assets.cartridge_format.clone(),
                standing: assets.standing.clone(),
                hud: Some(pictures),
                ordinary: Some(live.ordinary().clone()),
                scoped_supplies: None,
            },
            departure: departure.clone(),
        };
        let blackout::Transferred {
            blackout,
            video: live_video,
        } = live
            .into_blackout(
                &mut room,
                &mut video,
                blackout::Handover {
                    progress,
                    cartridge,
                    hud,
                },
            )
            .map_err(ShaftAdmissionFault::Transfer)?;
        let shaft = Shaft {
            blackout,
            room: placement,
            entry_door,
            landing: played::landing_site::State::new(area, maps, shadows),
        };
        let admitted = crate::State {
            mode: Some(ModeState::Escape(Box::new(escape_departure::State::Shaft(
                Box::new(shaft),
            )))),
            video: Some(live_video.into()),
            ..world
        };
        let loaded_content = Content {
            scene: Some(SceneContent::Escape(Box::new(content))),
            ..self.context.content.clone()
        };
        let production_rules = ProductionRules {
            played: None,
            ..self.context.rules.clone()
        };
        let next = Self::admit_world(admitted, self.selection, loaded_content, production_rules)
            .map_err(ShaftAdmissionFault::Admission)?;
        self.commit(next);
        Ok(())
    }
}

impl crate::State<OpeningMusicState> {
    fn arrived(&mut self, room: played::State, video: RoomVideo, clock: played::frame::State) {
        self.video = Some(crate::VideoState::Room(Box::new(video)));
        self.mode = Some(crate::ModeState::Played(Box::new(room)));
        self.frame_clock = Some(clock);
        self.progress = Some(Progress::default());
    }
}

impl RoomVideo {
    fn install_arrival_image(
        &mut self,
        platform: Box<crate::state::video::Video>,
        brightness: render::light::ScreenLight,
    ) {
        self.video = platform;
        self.published_light = Some(brightness);
    }
}

fn room_snapshot(world: crate::State<OpeningMusicState>) -> Result<RoomSnapshot, AdmissionFault> {
    let Some(crate::ModeState::Played(state)) = world.mode else {
        return Err(AdmissionFault::WrongScope);
    };
    Ok(RoomSnapshot {
        room: *state,
        video: world
            .video
            .and_then(crate::VideoState::into_room)
            .ok_or(AdmissionFault::WrongScope)?,
        cartridge: world.cartridge,
        clock: world.frame_clock.ok_or(AdmissionFault::WrongScope)?,
        progress: world.progress.ok_or(AdmissionFault::WrongScope)?,
    })
}

impl played::HudFrame {
    #[must_use]
    pub(in crate::production) fn stock_at_start(progress: &Progress) -> hud::StockAtStart {
        let inventory = &progress.inventory;
        hud::StockAtStart {
            counts: inventory.supplies.ammunition.map(|_, stock| stock.count),
            equipped: inventory.items_switched_on,
        }
    }

    #[must_use]
    pub(in crate::production) fn map_collected(
        progress: &Progress,
        area: types::Area,
    ) -> hud::AreaMap {
        if progress.maps[area].is_known() {
            hud::AreaMap::Collected
        } else {
            hud::AreaMap::Uncollected
        }
    }
}

const fn equipment_at_start(
    progress: &Progress,
    selected: Option<&::save_files::RunSnapshot>,
) -> ::save_files::Gear {
    let unnamed = match selected {
        Some(save) => save.profile.in_use.unnamed,
        None => ::save_files::UnnamedParts::NONE,
    };
    played::save_snapshot::equipped(&progress.inventory, unnamed)
}

pub(super) fn advance_room(
    world: &mut crate::State<OpeningMusicState>,
    cut: RoomCut<'_>,
    content: &played::Content,
    played_rules: Option<&played::Rules>,
) -> Result<RoomOutput, super::ProductionFault> {
    use super::ProductionFault;
    let crate::State {
        mode,
        video: current_video,
        cartridge: current_cartridge,
        frame_clock,
        progress: current_progress,
        ..
    } = world;
    let wrong_scope = ProductionFault::WrongScope;
    let Some(crate::ModeState::Played(room)) = mode else {
        return Err(wrong_scope);
    };
    let video = current_video
        .as_mut()
        .and_then(crate::VideoState::room_mut)
        .ok_or(wrong_scope)?;
    let cartridge = current_cartridge.as_deref_mut();
    let clock = frame_clock.as_mut().ok_or(wrong_scope)?;
    let progress = current_progress.as_mut().ok_or(wrong_scope)?;
    let rules = played_rules.ok_or(wrong_scope)?;
    let view = room.passage.room.entry.view.transform();
    let room_id = room.passage.room.id;
    let selected = cartridge.as_deref().and_then(front_end::Cartridge::started);
    let equipped = equipment_at_start(progress, selected);
    let timing = cut.frame.passing.timing;
    let hud::FrameCount(status_bar_frames) = clock.count;
    let reach = blackout::RoomCut {
        finished_before_work: FinishedPasses(clock.finished_frames),
        status_before_work: StatusBarFrames(status_bar_frames),
        publication: timing.publishes,
        display: cut.pictures.display,
    };
    let stepped = room
        .step(played::frame::RoomTurnFrame {
            room_video: video,
            clock,
            progress,
            turn: cut.frame,
            content,
            rules,
            sinks: cut.pictures,
        })
        .map_err(played_fault)?;
    let output = with_arrival_receipt(
        stepped,
        cartridge.filter(|_| timing.is_publishing()),
        &content.cartridge_format,
    )?;
    let blackout = step_blackout(
        room,
        blackout::LiveFrame {
            room_video: video,
            clock: *clock,
            progress,
        },
        &BlackoutTurn {
            handoff: output.blackout_handoff.as_ref(),
            next_mode: output.next_mode,
            language: cut.language,
            room_id,
            equipped,
            reach,
            view,
            timing,
        },
    )?;
    Ok(RoomOutput {
        room: output,
        blackout,
    })
}

struct BlackoutTurn<'turn> {
    handoff: Option<&'turn flow::modes::HandOn<actors::shaft::rotation::ElevatorLock>>,
    next_mode: Option<flow::modes::Mode>,
    language: Option<types::options::Language>,
    room_id: rooms::loader::RoomId,
    equipped: ::save_files::Gear,
    reach: blackout::RoomCut,
    view: crate::state::video::Mode7,
    timing: played::passage::Timing,
}

fn step_blackout(
    room: &mut played::State,
    frame: blackout::LiveFrame<'_>,
    turn: &BlackoutTurn<'_>,
) -> Result<Option<Blank>, super::ProductionFault> {
    match (&room.blackout, turn.handoff, turn.next_mode) {
        (None, Some(handoff), Some(front_end::Mode::Blackout)) => {
            enter_blackout(room, frame, handoff, turn).map(|()| None)
        }
        (_, Some(_), _) => Err(blackout_fault(super::blackout::Fault::State)),
        (Some(_), None, _) if turn.timing.work_begun.has_begun() => room
            .advance_blackout(
                frame,
                blackout::LiveStep {
                    standing: StandingFrame::from_locked(
                        &room.samus,
                        room.camera.position(),
                        turn.view,
                    ),
                    cut: turn.reach,
                },
            )
            .map_err(blackout_fault),
        (Some(live), None, _)
            if turn.reach.publication.should_publish() && live.is_publication_pending() =>
        {
            room.publish_blackout((frame.room_video, frame.clock), turn.reach)
                .map(|()| None)
                .map_err(blackout_fault)
        }
        (Some(_) | None, None, _) => Ok(None),
    }
}

fn enter_blackout(
    room: &mut played::State,
    frame: blackout::LiveFrame<'_>,
    handoff: &flow::modes::HandOn<actors::shaft::rotation::ElevatorLock>,
    turn: &BlackoutTurn<'_>,
) -> Result<(), super::ProductionFault> {
    let missing = || blackout_fault(super::blackout::Fault::OrdinaryHud);
    let language = turn.language.ok_or_else(missing)?;
    let name = data::assets::world::rooms::ROOMS
        .name(turn.room_id)
        .ok_or_else(missing)?;
    let [stock, _] = crate::exact::save_files::gear_words(&turn.equipped);
    let ordinary = room
        .ordinary_hud(StatusBarStock(stock), RoomName(name.to_owned()))
        .ok_or_else(missing)?;
    let published_light = frame.room_video.published_light();
    room.blackout = Some(
        LiveRoom::reached(
            room,
            frame,
            handoff,
            blackout::LiveInputs {
                cut: turn.reach,
                ordinary,
                language,
                published_light,
            },
        )
        .map_err(blackout_fault)?,
    );
    Ok(())
}

fn same_format(
    found: &crate::exact::save_files::Format,
    expected: &crate::exact::save_files::Format,
) -> Result<(), AdmissionFault> {
    if found == expected {
        Ok(())
    } else {
        Err(AdmissionFault::WrongScope)
    }
}

const fn blackout_fault(fault: blackout::Fault) -> super::ProductionFault {
    super::ProductionFault::Unsupported(super::Unsupported::Blackout(fault))
}

fn with_arrival_receipt(
    stepped: played::Outputs,
    published: Option<&mut front_end::Cartridge>,
    format: &crate::exact::save_files::Format,
) -> Result<played::Outputs, super::ProductionFault> {
    Ok(match published {
        Some(cartridge) => {
            let receipt = cartridge.arrival_published(format);
            played::Outputs {
                cartridge_work: Some(receipt.map_err(cartridge_fault).map_err(played_fault)?),
                ..stepped
            }
        }
        None => stepped,
    })
}

const fn played_fault(fault: played::Fault) -> super::ProductionFault {
    super::ProductionFault::Unsupported(super::Unsupported::Played(fault))
}

const fn cartridge_fault(fault: front_end::Fault) -> played::Fault {
    match fault {
        front_end::Fault::Cartridge(cartridge_fault) => played::Fault::Cartridge(cartridge_fault),
        front_end::Fault::CheckpointContent
        | front_end::Fault::CartridgeReceipt
        | front_end::Fault::ModeEnd
        | front_end::Fault::TwoFinished
        | front_end::Fault::TitleLeft
        | front_end::Fault::FileSelectLeft(_)
        | front_end::Fault::FileUnstarted
        | front_end::Fault::HandedOn(_)
        | front_end::Fault::IntroLanguage
        | front_end::Fault::IntroCoverage(_)
        | front_end::Fault::Opening(_)
        | front_end::Fault::Intro(_) => played::Fault::CartridgeReceipt,
    }
}

fn context_content(content: Arc<played::Content>) -> ProductionContent {
    Content {
        scene: Some(SceneContent::Played(content)),
        ..Content::default()
    }
}

fn context_rules(rules: Arc<played::Rules>) -> ProductionRules {
    Rules {
        played: Some(rules),
        ..Rules::default()
    }
}

pub(super) fn validate(
    state: &played::State,
    video: &RoomVideo,
    content: &played::Content,
) -> Result<(), AdmissionFault> {
    use played::Fault;
    content.movement.validate()?;
    let room = &state.passage.room;
    played::passage::admit_blocks(&room.blocks, &room.content).map_err(AdmissionFault::Played)?;
    room_geometry(room, content)?;
    state
        .sender
        .check(&content.effect_bank)
        .map_err(Fault::Sound)
        .map_err(AdmissionFault::Played)?;
    if video.video.is_valid_image() {
        warning_admitted(state, content)?;
        station_admitted(state, content)
    } else {
        Err(AdmissionFault::Played(Fault::VideoMemory))
    }
}

fn room_geometry(
    room: &played::passage::Room,
    content: &played::Content,
) -> Result<(), AdmissionFault> {
    let screens = &room.blocks.screens;
    let geometry = || AdmissionFault::Played(played::Fault::CameraTurn);
    let plan = content.loader.rooms.get(&room.id).ok_or_else(geometry)?;
    let size = types::Pair {
        x: usize::from(plan.size.x),
        y: usize::from(plan.size.y),
    };
    if screens.size.across() != plan.size.x
        || screens.size.down() != plan.size.y
        || camera::Room::new(screens.kinds.len(), size, plan.heights).as_ref() != Ok(&room.camera)
    {
        Err(geometry())
    } else {
        Ok(())
    }
}

fn warning_admitted(
    state: &played::State,
    content: &played::Content,
) -> Result<(), AdmissionFault> {
    match state.station.actors.warning() {
        Some(warning) => {
            if matches!(content.warning.as_ref(), Some(art) if art.can_accept(warning)) {
                Ok(())
            } else {
                Err(AdmissionFault::Played(played::Fault::Actor(
                    ActorFault::WARNING_STATE,
                )))
            }
        }
        None => Ok(()),
    }
}

fn station_admitted(
    state: &played::State,
    content: &played::Content,
) -> Result<(), AdmissionFault> {
    let actors = &state.station.actors;
    if !state.station.is_shaft_consistent()
        || !actors.can_restore_doors(&content.door_program)
        || !actors.can_restore_vents(&content.vent_content.programs)
        || !actors.is_overlay_admitted(&content.overlay_program)
        || !actors.has_restorable_ridley(&content.ridley)
        || !state
            .station
            .pad_and_cover
            .is_admitted_by(&content.pad_program)
    {
        Err(AdmissionFault::Played(played::Fault::Actor(
            ActorFault::STATION_STATE,
        )))
    } else {
        station_shaft(state, content)
    }
}

fn station_shaft(state: &played::State, content: &played::Content) -> Result<(), AdmissionFault> {
    state
        .station
        .validate_shaft_cursor(content)
        .map_err(AdmissionFault::Played)?;
    if let Some(shaft) = &state.station.escape_shaft {
        shaft
            .effects
            .validate(content.shaft_burst_art.as_ref())
            .map_err(AdmissionFault::Played)?;
    }
    Ok(())
}

#[cfg(test)]
mod equipment_tests;
