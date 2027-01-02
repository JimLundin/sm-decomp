use super::contacts;
use super::content::SceneInputs;
use super::played::room_video::RoomVideo;
pub(super) mod scope;
use super::{
    AdmissionFault, Content, Context, Identity, Production, Rules, SavedProduction, SceneContent,
    played, systems,
};
use super::{ProductionFault, SceneFrame, SceneOutputs, Unsupported};
use crate::content::encounter::Sources;
use crate::production::blackout::{self, Blank, LiveRoom, StandingFrame};
use crate::production::played::hud::EscapeHud;
use crate::production::played::station::ActorFault;
use data::assets::samus::looks;
use flow::modes::OpeningMusicState;
use played::front_end;
use scenes::blackout::{FinishedPasses, RoomName, StatusBarFrames, StatusBarStock};
use scope::RoomState;
use session::progress::Progress;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RoomSnapshot {
    pub room: played::State,
    pub video: Box<RoomVideo>,
    pub cartridge: Option<Box<front_end::Cartridge>>,
    pub clock: played::frame::State,
    pub progress: Progress,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerRoomSnapshot {
    pub room: RoomSnapshot,
    pub shots: Box<projectiles::State>,
}

#[derive(Clone, Copy, Debug)]
pub struct RoomCut<'a> {
    pub frame: played::Frame<'a>,
    pub pictures: played::RoomDisplay,
    pub language: Option<types::options::Language>,
}

impl<'a> From<played::Frame<'a>> for RoomCut<'a> {
    fn from(frame: played::Frame<'a>) -> Self {
        Self {
            frame,
            pictures: played::RoomDisplay::Encode,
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
    pub(super) content: Box<played::Content>,
    pub(super) rules: Box<played::Rules>,
    pub(super) identity: Identity,
}

impl Production {
    fn switch_scoped_look(&mut self, pack: Option<&looks::Pack>) -> Result<(), looks::Fault> {
        match (&mut self.admitted, &self.context.content.appearance) {
            (systems::Admitted::Played(scope), None) => {
                std::sync::Arc::make_mut(&mut scope.admission).switch_look(pack)
            }
            (systems::Admitted::Played(_), Some(_))
            | (systems::Admitted::Intro(_) | systems::Admitted::Escape(_), _) => {
                Err(looks::Fault::NoAppearance)
            }
            (systems::Admitted::FrontEnd(scope), _) => match scope.turn {
                systems::SceneProgress::Alone => {
                    switch_content_look(&mut self.context.content, pack)
                }
                systems::SceneProgress::WithProgress(_) => Err(looks::Fault::NoAppearance),
            },
            _ => switch_content_look(&mut self.context.content, pack),
        }
    }

    pub fn switch_look(&mut self, pack: Option<&looks::Pack>) -> Result<(), looks::Fault> {
        let Some(journey) = &mut self.journey else {
            return self.switch_scoped_look(pack);
        };
        if let (Some(station), systems::Admitted::Played(scope)) =
            (journey.switch_look(pack)?, &mut self.admitted)
        {
            scope.install_look(station);
        }
        Ok(())
    }
}

fn switch_content_look(
    content: &mut Content,
    pack: Option<&looks::Pack>,
) -> Result<(), looks::Fault> {
    let appearance = match (&mut content.appearance, &mut content.scene) {
        (Some(clips), None) => Ok(clips.as_mut()),
        (None, Some(SceneContent::Played(room))) => Ok(&mut room.appearance),
        _ => Err(looks::Fault::NoAppearance),
    }?;
    appearance.switch_look(pack)
}

pub struct ArrivalSeed<'a> {
    pub arrival: super::flight_admission::ArrivalCarry,
    pub light: render::light::ScreenLight,
    pub colours: render::Palettes,
    pub displayed: &'a render::Palette,
}

impl RoomAdmission {
    pub(super) fn switch_look(&mut self, pack: Option<&looks::Pack>) -> Result<(), looks::Fault> {
        self.content.appearance.switch_look(pack)
    }

    pub fn new(content: played::Content, rules: played::Rules) -> Result<Self, AdmissionFault> {
        content.check_encounter(&rules)?;
        let identity = SceneInputs::station(Box::new(content.clone()), rules.clone())
            .context()?
            .identity;
        Ok(Self {
            content: Box::new(content),
            rules: Box::new(rules),
            identity,
        })
    }

    #[must_use]
    pub const fn content(&self) -> &played::Content {
        &self.content
    }

    #[must_use]
    pub const fn rules(&self) -> &played::Rules {
        &self.rules
    }

    pub fn admit(&self, snapshot: RoomSnapshot) -> Result<Production, AdmissionFault> {
        RoomState::new(snapshot, None).production(self.context())
    }

    pub fn admit_power(
        &self,
        snapshot: PowerRoomSnapshot,
        power: Box<crate::weapons_projectiles_bridge::PowerContent>,
        rules: projectiles::Rules,
    ) -> Result<Production, AdmissionFault> {
        self.admit_pool(snapshot, contacts::Beam { power, rules }, None)
    }

    pub fn admit_contacts(
        &self,
        mut snapshot: PowerRoomSnapshot,
        beam: contacts::Beam,
        admission: contacts::Admission<'_>,
    ) -> Result<Production, AdmissionFault> {
        let policy = admission.apply(&mut snapshot.room.room, self.content(), self.rules())?;
        self.admit_pool(snapshot, beam, Some(policy))
    }

    fn admit_pool(
        &self,
        snapshot: PowerRoomSnapshot,
        contacts::Beam { power, rules }: contacts::Beam,
        door_contacts: Option<contacts::Policy>,
    ) -> Result<Production, AdmissionFault> {
        let inputs = self.inputs();
        let context = SceneInputs {
            content: Content {
                projectiles: Some(super::ProjectileContent::Ordinary(power)),
                ..inputs.content
            },
            rules: Rules {
                projectiles: rules,
                door_contacts,
                ..inputs.rules
            },
        }
        .context()?;
        RoomState::new(snapshot.room, Some(snapshot.shots)).production(context)
    }

    pub fn into_power_room(production: Production) -> Result<PowerRoomSnapshot, AdmissionFault> {
        let scope = production.admitted.into_played()?;
        let armed = scope.armed.ok_or(AdmissionFault::WrongScope)?;
        Ok(PowerRoomSnapshot {
            room: *scope.snapshot,
            shots: armed.shots,
        })
    }

    pub fn seed_arrival(
        &self,
        ArrivalSeed {
            arrival,
            light,
            colours,
            displayed,
        }: ArrivalSeed<'_>,
        mut clock: played::frame::State,
    ) -> Result<Production, AdmissionFault> {
        let played::start::StartedRoom { room, mut video } = played::State::new_game(
            self.sources(),
            played::start::NewGame {
                arrival,
                brightness: light,
            },
            colours,
            &mut clock,
        )
        .map_err(AdmissionFault::Played)?;
        video.video.batch.begin_sprite_table(self.rules.sprites);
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
        let (
            Some(SceneContent::CeresFlight(content)),
            Some(
                current @ crate::State {
                    mode: Some(crate::ModeState::CeresFlight(state)),
                    video: Some(crate::VideoState::Platform(outgoing)),
                    frame_clock: Some(frame_clock),
                    projectiles: None,
                    figure: None,
                    ..
                },
            ),
        ) = (&flight.context.content.scene, flight.composed())
        else {
            return Err(AdmissionFault::WrongScope);
        };
        systems::check_scope(flight.selection(), systems::scene_selection())?;
        same_format(content.format(), &self.content.cartridge_format)?;
        let mut clock = *frame_clock;
        let played::start::StartedRoom { room, video } =
            self.arrival(state, outgoing, &mut clock)?;
        let arrived = RoomState::arrived(
            current,
            RoomSnapshot {
                room,
                video: Box::new(video),
                clock,
                cartridge: current.cartridge.clone(),
                progress: Progress::default(),
            },
        );
        let active = flight
            .context
            .for_scene(self.inputs(), flight.context.rules.departure)?;
        flight.commit(arrived.production(active)?);
        Ok(())
    }

    fn arrival(
        &self,
        state: &super::flight_admission::Continuation<OpeningMusicState>,
        outgoing: &crate::state::video::Video,
        clock: &mut played::frame::State,
    ) -> Result<played::start::StartedRoom, AdmissionFault> {
        let played::flight::Stage::Arrival(brightness) = state.journey.stage else {
            return Err(AdmissionFault::WrongScope);
        };
        let colours = render::Palettes {
            current: state.palette.clone(),
            target: state.goal.colours(),
        };
        let played::start::StartedRoom { room, mut video } = played::State::new_game(
            self.sources(),
            played::start::NewGame {
                arrival: state.arrival,
                brightness,
            },
            colours,
            clock,
        )
        .map_err(AdmissionFault::Played)?;
        let platform = Box::new(outgoing.clone());
        video.install_arrival_image(platform, brightness, self.rules.sprites);
        video
            .arrive_with(state.sprites.as_ref())
            .map_err(AdmissionFault::Played)?;
        Ok(played::start::StartedRoom { room, video })
    }

    pub fn into_room(production: Production) -> Result<RoomSnapshot, AdmissionFault> {
        production.admitted.into_room()
    }

    fn inputs(&self) -> SceneInputs {
        SceneInputs::station(self.content.clone(), self.rules.as_ref().clone())
    }

    pub(super) fn context(&self) -> Context {
        let SceneInputs { content, rules } = self.inputs();
        Context {
            content,
            rules,
            identity: self.identity,
        }
    }

    pub(super) fn sources(&self) -> Sources<'_> {
        Sources {
            content: &self.content,
            rules: &self.rules,
        }
    }

    pub fn begin_encounter(
        &self,
        mut snapshot: RoomSnapshot,
    ) -> Result<Production, AdmissionFault> {
        let station = &mut snapshot.room.station;
        if station.warning_wait.is_some() {
            return Err(AdmissionFault::Played(played::Fault::Actor(
                ActorFault::STATION_STATE,
            )));
        }
        let wait = self
            .content
            .begin_encounter(
                snapshot.room.passage.room.destination(),
                &self.rules,
                &station.actors,
            )
            .map_err(AdmissionFault::Played)?;
        station.begin_warning(wait);
        self.admit(snapshot)
    }

    pub fn save(&self, snapshot: &RoomSnapshot) -> Result<SavedProduction, canonical::EncodeError> {
        Ok(SavedProduction {
            state: canonical::try_to_bytes(&RoomState::new(snapshot.clone(), None))?,
            file: None,
            selection: systems::scene_selection(),
            identity: self.identity,
        })
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<RoomSnapshot, AdmissionFault> {
        saved.require_scoped()?;
        Production::restore_admitted(saved, &mut self.context(), systems::scene_selection())?
            .into_room()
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
        let _ = self.start_shaft(departure)?;
        Ok(())
    }

    pub(super) fn start_shaft(
        &mut self,
        departure: &played::departure::Content,
    ) -> Result<EscapeHud, ShaftAdmissionFault> {
        let scope = self
            .room_scope()
            .filter(|scope| scope.armed.is_none())
            .ok_or(ShaftAdmissionFault::Scope)?;
        let mut room = scope.snapshot.room.clone();
        let mut video = scope.snapshot.video.clone();
        let progress = &scope.snapshot.progress;
        let world = scope.leaving();
        let cartridge = world
            .cartridge
            .as_deref()
            .ok_or(ShaftAdmissionFault::Cartridge)?;
        let leaving = ceres_departure(&room, cartridge, progress)?;
        let shadows = room
            .departure_shadows(&video)
            .ok_or(ShaftAdmissionFault::Shadows)?;
        let live = room.blackout.take().ok_or(ShaftAdmissionFault::Scope)?;
        let assets = scope.admission.content();
        let hud = room.locked_hud();
        let inputs = room.escape_hud(progress, live.ordinary().clone());
        let content = inputs.departure_content(assets, scope.admission.rules(), departure);
        let leaving_room = blackout::RoomDeparture {
            room: &mut room,
            room_video: &mut video,
            progress,
        };
        let transferred = transfer(live, leaving_room, cartridge, hud)?;
        let shaft = departure_shaft(leaving, shadows, transferred.state);
        let admitted = shaft_world(world, shaft, transferred.video);
        let sprites = scope.admission.rules().sprites;
        self.admit_departure(admitted, content, sprites)?;
        Ok(inputs)
    }

    fn admit_departure(
        &mut self,
        admitted: crate::State<OpeningMusicState>,
        content: super::escape_departure::Content,
        sprites: render::budget::Rules,
    ) -> Result<(), ShaftAdmissionFault> {
        let next = self
            .context
            .escape_context(content, sprites)
            .and_then(|context| context.admit(Box::new(admitted), self.selection()))
            .map_err(ShaftAdmissionFault::Admission)?;
        self.commit(next);
        Ok(())
    }
}

fn transfer(
    live: LiveRoom,
    room: blackout::RoomDeparture<'_>,
    cartridge: &front_end::Cartridge,
    hud: blackout::LockedHud,
) -> Result<blackout::Transferred, ShaftAdmissionFault> {
    live.into_blackout(room, cartridge, hud)
        .map_err(ShaftAdmissionFault::Transfer)
}

fn ceres_departure(
    room: &played::State,
    cartridge: &front_end::Cartridge,
    progress: &Progress,
) -> Result<played::departure::DepartureRoom, ShaftAdmissionFault> {
    cartridge
        .started()
        .and_then(|selected| room.departure_room(selected, progress))
        .filter(|leaving| leaving.area == played::landing_site::Area::Ceres)
        .ok_or(ShaftAdmissionFault::Placement)
}

fn departure_shaft(
    played::departure::DepartureRoom {
        room,
        entered_through,
        area,
        maps,
    }: played::departure::DepartureRoom,
    shadows: played::landing_site::ShadowTilemaps,
    blackout: blackout::State,
) -> super::escape_departure::Shaft {
    super::escape_departure::Shaft {
        blackout,
        room,
        entry_door: entered_through,
        landing: played::landing_site::State::new(area, maps, shadows),
    }
}

fn shaft_world(
    world: crate::State<OpeningMusicState>,
    shaft: super::escape_departure::Shaft,
    video: Box<crate::state::video::Video>,
) -> crate::State<OpeningMusicState> {
    crate::State {
        mode: Some(crate::ModeState::Escape(Box::new(
            super::escape_departure::State::Shaft(Box::new(shaft)),
        ))),
        video: Some(video.into()),
        ..world
    }
}

impl Context {
    pub(super) fn restore_escape_context(
        &self,
        hud: &EscapeHud,
        cartridge: &crate::content::NewGameContent,
    ) -> Result<Box<Self>, AdmissionFault> {
        let rooms = &cartridge.rooms;
        let escape = hud.departure_content(&rooms.content, &rooms.rules, &cartridge.departure);
        self.escape_context(escape, rooms.rules.sprites)
            .map(Box::new)
    }

    fn escape_context(
        &self,
        escape: super::escape_departure::Content,
        sprites: render::budget::Rules,
    ) -> Result<Self, AdmissionFault> {
        self.for_scene(
            SceneInputs {
                content: Content {
                    scene: Some(SceneContent::Escape(Box::new(escape))),
                    ..Content::default()
                },
                rules: Rules::default(),
            },
            self.rules.departure.with_sprites(sprites),
        )
    }
}

impl EscapeHud {
    fn departure_content(
        &self,
        assets: &played::Content,
        rules: &played::Rules,
        departure: &played::departure::Content,
    ) -> super::escape_departure::Content {
        super::escape_departure::Content {
            shaft: blackout::Content {
                figures: assets.clock_figures.clone(),
                format: assets.cartridge_format.clone(),
                standing: assets.standing.clone(),
                hud: Some(self.content(assets, rules)),
                ordinary: Some(self.ordinary.clone()),
                scoped_supplies: None,
            },
            departure: departure.clone(),
        }
    }
}

impl RoomVideo {
    pub(super) fn check_sprites(&self, rules: render::budget::Rules) -> Result<(), played::Fault> {
        if self.has_sprite_rules(rules) {
            Ok(())
        } else {
            Err(played::Fault::VideoMemory)
        }
    }

    fn install_arrival_image(
        &mut self,
        platform: Box<crate::state::video::Video>,
        brightness: render::light::ScreenLight,
        sprites: render::budget::Rules,
    ) {
        self.video = platform;
        self.video.batch.begin_sprite_table(sprites);
        self.published_light = Some(brightness);
    }
}

impl scope::Played {
    fn leaving(&self) -> crate::State<OpeningMusicState> {
        crate::State {
            movement: self.carried.movement,
            appearance: self.carried.appearance,
            camera: self.carried.camera,
            audio: self.carried.audio.clone(),
            frame_clock: Some(self.snapshot.clock),
            progress: Some(self.snapshot.progress.clone()),
            cartridge: self.snapshot.cartridge.clone(),
            ..crate::State::default()
        }
    }
}

impl systems::Admitted {
    fn into_played(self) -> Result<Box<scope::Played>, AdmissionFault> {
        let Self::Played(scope) = self else {
            return Err(AdmissionFault::WrongScope);
        };
        Ok(scope)
    }

    fn into_room(self) -> Result<RoomSnapshot, AdmissionFault> {
        let unarmed = match self {
            Self::Played(scope) => match scope.armed {
                None => Some(scope.snapshot),
                Some(_) => None,
            },
            Self::Composed { world, .. } => {
                let state = RoomState::from_scene(*world)?;
                match state.shots {
                    None => Some(state.snapshot),
                    Some(_) => None,
                }
            }
            Self::Escape(_)
            | Self::Intro(_)
            | Self::FrontEnd(_)
            | Self::Appearance(_)
            | Self::Progress(_)
            | Self::Camera(_) => None,
        };
        Ok(*unarmed.ok_or(AdmissionFault::WrongScope)?)
    }
}

impl RoomState<Box<RoomSnapshot>, scope::Carried, Box<projectiles::State>> {
    fn arrived(current: &crate::State<OpeningMusicState>, snapshot: RoomSnapshot) -> Self {
        Self {
            snapshot: Box::new(snapshot),
            carried: scope::Carried {
                movement: current.movement,
                appearance: current.appearance,
                camera: current.camera,
                audio: current.audio.clone(),
            },
            shots: None,
        }
    }

    fn production(self, mut context: Context) -> Result<Production, AdmissionFault> {
        Ok(Production {
            journey: None,
            admitted: self.admit(&mut context)?,
            context: Box::new(context),
        })
    }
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
    mut played: PlayedWorld<'_>,
    cut: RoomCut<'_>,
    sources: Sources<'_>,
    contacts: Option<&mut contacts::Work<'_>>,
) -> Result<RoomOutput, super::ProductionFault> {
    let content = sources.content;
    let held = HeldRoom::of(played.room, played.progress, played.cartridge.as_deref());
    let timing = cut.frame.passing.timing;
    let reach = room_reach(*played.clock, timing, cut.pictures);
    let stepped = played.step(&cut, sources, contacts)?;
    let output = with_arrival_receipt(
        stepped,
        played.cartridge.filter(|_| timing.is_publishing()),
        &content.cartridge_format,
    )?;
    let blackout = BlackoutTurn {
        room: played.room,
        room_video: played.video,
        progress: played.progress,
        clock: *played.clock,
        reach,
        language: cut.language,
        held,
        timing,
    }
    .step(&output)?;
    Ok(RoomOutput {
        room: output,
        blackout,
    })
}

pub(super) struct PlayedWorld<'a> {
    room: &'a mut played::State,
    video: &'a mut RoomVideo,
    cartridge: Option<&'a mut front_end::Cartridge>,
    clock: &'a mut played::frame::State,
    progress: &'a mut Progress,
}

impl<'a> From<&'a mut RoomSnapshot> for PlayedWorld<'a> {
    fn from(snapshot: &'a mut RoomSnapshot) -> Self {
        Self {
            room: &mut snapshot.room,
            video: &mut snapshot.video,
            cartridge: snapshot.cartridge.as_deref_mut(),
            clock: &mut snapshot.clock,
            progress: &mut snapshot.progress,
        }
    }
}

impl PlayedWorld<'_> {
    pub(super) fn advance(
        self,
        sources: Sources<'_>,
        frame: SceneFrame<'_>,
    ) -> Result<SceneOutputs, ProductionFault> {
        if let SceneFrame::Played(cut) = frame {
            return advance_room(self, cut, sources, None)
                .map(|out| SceneOutputs::Played(Box::new(out)));
        }
        let SceneFrame::RidleyFlyby(passing) = frame else {
            return Err(ProductionFault::WrongScope);
        };
        self.room
            .step_flyby(
                &mut played::station::FlybyWork {
                    room_video: self.video,
                    clock: self.clock,
                    progress: self.progress,
                    passing,
                },
                sources.content,
                sources.rules,
            )
            .map(|out| SceneOutputs::RidleyFlyby(Box::new(out)))
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::Played(fault)))
    }

    fn step(
        &mut self,
        cut: &RoomCut<'_>,
        Sources { content, rules }: Sources<'_>,
        contacts: Option<&mut contacts::Work<'_>>,
    ) -> Result<played::Outputs, super::ProductionFault> {
        self.room
            .step_room(
                played::frame::RoomTurnFrame {
                    room_video: self.video,
                    clock: self.clock,
                    progress: self.progress,
                    turn: cut.frame,
                    content,
                    rules,
                    display: cut.pictures,
                },
                contacts,
            )
            .map_err(played_fault)
    }
}

pub(super) fn advance_mixed(
    world: &mut crate::State<OpeningMusicState>,
    content: &played::Content,
    rules: &played::Rules,
    frame: SceneFrame<'_>,
) -> Result<SceneOutputs, ProductionFault> {
    let sources = Sources { content, rules };
    mixed_room(world)?.advance(sources, frame)
}

fn mixed_room(
    world: &mut crate::State<OpeningMusicState>,
) -> Result<PlayedWorld<'_>, super::ProductionFault> {
    let crate::State {
        mode: Some(crate::ModeState::Played(room)),
        video: Some(crate::VideoState::Room(video)),
        cartridge,
        frame_clock: Some(clock),
        progress: Some(progress),
        ..
    } = world
    else {
        return Err(ProductionFault::WrongScope);
    };
    Ok(PlayedWorld {
        room,
        video,
        cartridge: cartridge.as_deref_mut(),
        clock,
        progress,
    })
}

struct HeldRoom {
    view: types::ceres_shaft::ShaftView,
    room_id: rooms::loader::RoomId,
    equipped: ::save_files::Gear,
}

impl HeldRoom {
    fn of(
        room: &played::State,
        progress: &Progress,
        cartridge: Option<&front_end::Cartridge>,
    ) -> Self {
        let selected = cartridge.and_then(front_end::Cartridge::started);
        Self {
            view: room.passage.room.entry.view.room.transform,
            room_id: room.passage.room.id,
            equipped: equipment_at_start(progress, selected),
        }
    }
}

const fn room_reach(
    clock: played::frame::State,
    timing: played::passage::Timing,
    display: played::RoomDisplay,
) -> blackout::RoomCut {
    let hud::FrameCount(status_bar_frames) = clock.count;
    blackout::RoomCut {
        finished_before_work: FinishedPasses(clock.finished_frames),
        status_before_work: StatusBarFrames(status_bar_frames),
        publication: timing.publishes,
        display,
    }
}

struct BlackoutTurn<'a> {
    room: &'a mut played::State,
    room_video: &'a mut RoomVideo,
    progress: &'a mut Progress,
    clock: played::frame::State,
    reach: blackout::RoomCut,
    language: Option<types::options::Language>,
    held: HeldRoom,
    timing: played::passage::Timing,
}

impl BlackoutTurn<'_> {
    fn step(self, output: &played::Outputs) -> Result<Option<Blank>, super::ProductionFault> {
        match (
            &self.room.blackout,
            output.blackout_handoff.as_ref(),
            output.next_mode,
        ) {
            (None, Some(handoff), Some(front_end::Mode::Blackout)) => self.enter(handoff),
            (_, Some(_), _) => Err(blackout_fault(super::blackout::Fault::State)),
            (Some(_), None, _) if self.timing.work_begun.has_begun() => self.advance(),
            (Some(live), None, _)
                if self.reach.publication.should_publish() && live.is_publication_pending() =>
            {
                self.publish()
            }
            _ => Ok(None),
        }
    }

    fn enter(
        self,
        handoff: &flow::modes::HandOn<actors::shaft::rotation::ElevatorLock>,
    ) -> Result<Option<Blank>, super::ProductionFault> {
        enter_blackout(BlackoutEntry {
            room: self.room,
            room_video: self.room_video,
            clock: self.clock,
            handoff,
            reach: self.reach,
            language: self.language,
            room_id: self.held.room_id,
            equipped: &self.held.equipped,
        })
    }

    fn advance(self) -> Result<Option<Blank>, super::ProductionFault> {
        let room = self.room;
        let standing =
            StandingFrame::from_locked(&room.samus, room.camera.position(), self.held.view);
        room.advance_blackout(
            blackout::RoomMachine {
                room_video: self.room_video,
                clock: self.clock,
                progress: self.progress,
            },
            standing,
            self.reach,
        )
        .map_err(blackout_fault)
    }

    fn publish(self) -> Result<Option<Blank>, super::ProductionFault> {
        self.room
            .publish_blackout(
                blackout::RoomScreen {
                    room_video: self.room_video,
                    clock: self.clock,
                },
                self.reach,
            )
            .map_err(blackout_fault)?;
        Ok(None)
    }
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

struct BlackoutEntry<'a> {
    room: &'a mut played::State,
    room_video: &'a mut played::room_video::RoomVideo,
    clock: played::frame::State,
    handoff: &'a flow::modes::HandOn<actors::shaft::rotation::ElevatorLock>,
    reach: blackout::RoomCut,
    language: Option<types::options::Language>,
    room_id: rooms::loader::RoomId,
    equipped: &'a ::save_files::Gear,
}

fn enter_blackout(
    entry: BlackoutEntry<'_>,
) -> Result<Option<blackout::Blank>, super::ProductionFault> {
    let inputs = live_inputs(&entry)?;
    let BlackoutEntry {
        room,
        room_video,
        clock,
        handoff,
        reach,
        ..
    } = entry;
    let live = LiveRoom::reached(
        blackout::RoomEntry {
            room,
            room_video,
            clock,
        },
        handoff,
        reach,
        inputs,
    )
    .map_err(blackout_fault)?;
    room.hold_blackout(live);
    Ok(None)
}

fn live_inputs(entry: &BlackoutEntry<'_>) -> Result<blackout::LiveInputs, super::ProductionFault> {
    let missing = || blackout_fault(super::blackout::Fault::OrdinaryHud);
    let language = entry.language.ok_or_else(missing)?;
    let name = data::assets::world::rooms::ROOMS
        .name(entry.room_id)
        .ok_or_else(missing)?;
    let [stock, _] = crate::exact::save_files::gear_words(entry.equipped);
    let ordinary = entry
        .room
        .ordinary_hud(StatusBarStock(stock), RoomName(name.to_owned()))
        .ok_or_else(missing)?;
    Ok(blackout::LiveInputs {
        ordinary,
        language,
        published_light: entry.room_video.published_light(),
    })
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

pub(super) fn validate(
    state: &played::State,
    video: &RoomVideo,
    content: &played::Content,
    rules: &played::Rules,
) -> Result<(), AdmissionFault> {
    use played::Fault;
    content.check_encounter(rules)?;
    content.movement.validate()?;
    let room = &state.passage.room;
    played::passage::admit_blocks(&room.blocks, &room.content).map_err(AdmissionFault::Played)?;
    room_geometry(room, content)?;
    let sets = room.owner_sets(content).map_err(AdmissionFault::Played)?;
    check_effect_owners(&state.station.actors, sets)
        .map_err(|_| AdmissionFault::Played(Fault::Actor(ActorFault::STATION_STATE)))?;
    state
        .sender
        .check(&content.effect_bank)
        .map_err(Fault::Sound)
        .map_err(AdmissionFault::Played)?;
    video
        .check_sprites(rules.sprites)
        .map_err(AdmissionFault::Played)?;
    station_admitted(state, content, rules)
}

fn check_effect_owners(
    actors: &actors::population::roster::StationActors,
    sets: &render::OwnerSets,
) -> Result<(), render::NoOwnerSet> {
    use actors::warning::picture::WarningPalette;
    use data::assets::actors::{BEACON_OWNER, warning_owner};

    if actors.has_lights() {
        let _ = sets.tile(BEACON_OWNER)?;
    }
    if actors.warning().is_some() || actors.ridley().is_some() {
        let _ = sets.tile(warning_owner(WarningPalette::HeadingText))?;
        let _ = sets.tile(warning_owner(WarningPalette::English))?;
    }
    Ok(())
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

fn admit_roster(
    station: &played::station::State,
    content: &played::Content,
    warning: Option<&actors::warning::picture::WarningContent<'_, data::assets::art::Tile>>,
) -> Result<(), actors::population::ActorRestoreRefusal> {
    station.actors.admit(&actors::population::ActorContent {
        doors: &content.door_program,
        vents: &content.vent_content.programs,
        overlay: &content.overlay_program,
        ridley: &content.ridley,
        warning,
    })
}

fn check_roster(
    state: &played::State,
    sources: Sources<'_>,
) -> Result<Result<(), actors::population::ActorRestoreRefusal>, played::Fault> {
    let station = &state.station;
    let content = sources.content;
    if station.actors.last_ridley().is_none() || content.warning.is_none() {
        return match station.warning_wait {
            Some(_) => Err(played::Fault::Actor(ActorFault::STATION_STATE)),
            None => Ok(admit_roster(station, content, None)),
        };
    }
    sources.selected(
        state.passage.room.destination(),
        Some(&station.actors),
        |encounter, _| check_active_roster(station, content, encounter),
    )
}

fn check_active_roster(
    station: &played::station::State,
    content: &played::Content,
    encounter: &actors::population::encounter::WarningEncounter<'_, data::assets::art::Tile>,
) -> Result<Result<(), actors::population::ActorRestoreRefusal>, played::Fault> {
    let check = admit_roster(station, content, Some(encounter.definition()));
    if check.is_ok() {
        let _ = encounter.restore(station.saved_encounter())?;
    }
    Ok(check)
}

fn station_admitted(
    state: &played::State,
    content: &played::Content,
    rules: &played::Rules,
) -> Result<(), AdmissionFault> {
    use actors::population::ActorRestoreRefusal;
    let station = &state.station;
    let result = check_roster(state, Sources { content, rules }).map_err(AdmissionFault::Played)?;
    let invalid = AdmissionFault::Played(played::Fault::Actor(ActorFault::STATION_STATE));
    let warning_refused = matches!(
        result,
        Err(ActorRestoreRefusal::MissingWarningContent | ActorRestoreRefusal::WarningPhase)
    );
    if !warning_refused && !station.is_shaft_consistent() {
        return Err(invalid);
    }
    result
        .map_err(played::Fault::ActorRestore)
        .map_err(AdmissionFault::Played)?;
    if !station.pad_cover.is_admitted_by(&content.pad_program) {
        return Err(invalid);
    }
    station_shaft(state, content)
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
