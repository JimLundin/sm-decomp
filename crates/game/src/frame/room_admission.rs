use super::played::room_video::RoomVideo;
use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    Rules, SavedProduction, SceneContent, played, systems,
};
use crate::production::blackout::{
    LiveRoom, Publication, ReadyForBlank, RoomCut as ReachCut, StandingFrame,
};
use crate::production::played::station::ActorFault;
use played::front_end;
use scenes::blackout::{FinishedPasses, RoomName, StatusBarFrames, StatusBarStock};
use session::progress::Progress;
use std::ops::Deref;
use std::sync::Arc;

pub type RoomSnapshot = (
    played::State,
    Box<RoomVideo>,
    Option<Box<front_end::Cartridge>>,
    played::frame::State,
    Progress,
);

#[derive(Clone, Copy, Debug)]
pub struct RoomCut<'a> {
    pub frame: played::Frame<'a>,
    pub pictures: played::PictureSinks,
    pub language: Option<types::options::Language>,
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
    pub blackout: Option<ReadyForBlank>,
}

#[derive(Clone)]
pub struct RoomAdmission {
    content: Arc<played::Content>,
    rules: Arc<played::Rules>,
    identity: Identity,
}

impl RoomAdmission {
    pub fn new(content: played::Content, rules: played::Rules) -> Result<Self, AdmissionFault> {
        let content = Arc::new(content);
        let rules = Arc::new(rules);
        let identity = Identity::new(
            &context_content(Arc::clone(&content)),
            &context_rules(Arc::clone(&rules)),
        )?;
        Ok(Self {
            content,
            rules,
            identity,
        })
    }

    #[must_use]
    pub fn rules(&self) -> &played::Rules {
        &self.rules
    }

    pub fn admit(&self, snapshot: RoomSnapshot) -> Result<Production, AdmissionFault> {
        Production::admit_known_scene(room_world(snapshot), self.context())
    }

    pub fn seed_arrival(
        &self,
        initial: (
            super::flight_admission::ArrivalCarry,
            render::light::ScreenLight,
        ),
        colours: render::Palettes,
        mut clock: played::frame::State,
    ) -> Result<Production, AdmissionFault> {
        let (room, video) = played::State::new_game(&self.content, initial, colours, &mut clock)
            .map_err(AdmissionFault::Played)?;
        self.admit((room, Box::new(video), None, clock, Progress::default()))
    }

    pub fn after_flight(
        &self,
        flight: &mut Production,
        colours: render::Palettes,
    ) -> Result<(), AdmissionFault> {
        use crate::{ModeState, VideoState};
        let Some(SceneContent::CeresFlight(content)) = &flight.context.content.scene else {
            return Err(AdmissionFault::WrongScope);
        };
        let state = flight.flight().ok_or(AdmissionFault::WrongScope)?;
        let played::flight::Stage::Arrival(brightness) = state.journey.stage else {
            return Err(AdmissionFault::WrongScope);
        };
        systems::check_scope(flight.selection, systems::scene_selection())?;
        if content.format() != &self.cartridge_format {
            return Err(AdmissionFault::WrongScope);
        }
        let mut clock = flight.state.frame_clock.ok_or(AdmissionFault::WrongScope)?;
        let (room, mut video) = played::State::new_game(
            &self.content,
            (state.arrival, brightness),
            colours,
            &mut clock,
        )
        .map_err(AdmissionFault::Played)?;
        let mut world = flight.state.clone();
        video.video = world
            .video
            .take()
            .and_then(VideoState::into_platform)
            .ok_or(AdmissionFault::WrongScope)?;
        world.video = Some(VideoState::Room(Box::new(video)));
        world.mode = Some(ModeState::Played(Box::new(room)));
        world.frame_clock = Some(clock);
        world.progress = Some(Progress::default());
        let content = Content {
            scene: Some(SceneContent::Played(Arc::clone(&self.content))),
            ..flight.context.content.clone()
        };
        let rules = Rules {
            ceres_flight: None,
            played: Some(Arc::clone(&self.rules)),
            ..flight.context.rules.clone()
        };
        *flight = Production::admit((world, flight.selection), content, rules)?;
        Ok(())
    }

    pub fn into_room(production: Production) -> Result<RoomSnapshot, AdmissionFault> {
        room_snapshot(*production.state)
    }

    fn context(&self) -> Context {
        Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(Arc::clone(&self.rules)),
            identity: self.identity,
        }
    }

    pub fn save(
        &self,
        (state, video, cartridge, clock, progress): (
            &played::State,
            &RoomVideo,
            Option<&front_end::Cartridge>,
            played::frame::State,
            &Progress,
        ),
    ) -> Result<SavedProduction, canonical::EncodeError> {
        SavedProduction::for_scene(
            &room_world((
                state.clone(),
                Box::new(video.clone()),
                cartridge.cloned().map(Box::new),
                clock,
                progress.clone(),
            )),
            self.identity,
        )
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<RoomSnapshot, AdmissionFault> {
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
        hud: super::blackout::LockedHud,
        content: super::escape_departure::Content,
        departure: played::departure::Rules,
    ) -> Result<(), ShaftAdmissionFault> {
        use super::escape_departure::{Shaft, State as Escape};
        use crate::{ModeState, VideoState};

        systems::check_scope(self.selection, systems::scene_selection())
            .map_err(|_| ShaftAdmissionFault::Scope)?;
        let mut world = self.state.clone();
        let Some(ModeState::Played(mut room)) = world.mode.take() else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let Some(VideoState::Room(mut video)) = world.video.take() else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let (Some(_), Some(progress)) = (world.frame_clock, world.progress.as_ref()) else {
            return Err(ShaftAdmissionFault::Scope);
        };
        let cartridge = world
            .cartridge
            .as_deref()
            .ok_or(ShaftAdmissionFault::Cartridge)?;
        let (placement, entry_door, area, maps) = cartridge
            .started()
            .and_then(|selected| room.departure_room(selected, progress))
            .filter(|(_, _, area, _)| *area == played::landing_site::Area::Ceres)
            .ok_or(ShaftAdmissionFault::Placement)?;
        let shadows = room
            .departure_shadows(&video)
            .ok_or(ShaftAdmissionFault::Shadows)?;
        let live = room.blackout.take().ok_or(ShaftAdmissionFault::Scope)?;
        let (blackout, video) = live
            .into_blackout((&mut room, &mut video, progress), cartridge, hud)
            .map_err(ShaftAdmissionFault::Transfer)?;
        let shaft = Shaft {
            blackout,
            room: placement,
            entry_door,
            landing: played::landing_site::State::new(area, maps, shadows),
        };
        world.mode = Some(ModeState::Escape(Box::new(Escape::Shaft(Box::new(shaft)))));
        world.video = Some(video.into());
        let content = Content {
            scene: Some(SceneContent::Escape(Box::new(content))),
            ..self.context.content.clone()
        };
        let rules = ProductionRules {
            departure,
            played: None,
            ..self.context.rules.clone()
        };
        *self = Self::admit_world(*world, self.selection, content, rules)
            .map_err(ShaftAdmissionFault::Admission)?;
        Ok(())
    }
}

fn room_world((room, video, cartridge, frame_clock, progress): RoomSnapshot) -> crate::State {
    crate::State {
        mode: Some(crate::ModeState::Played(Box::new(room))),
        video: Some(crate::VideoState::Room(video)),
        cartridge,
        frame_clock: Some(frame_clock),
        progress: Some(progress),
        ..crate::State::default()
    }
}

fn room_snapshot(world: crate::State) -> Result<RoomSnapshot, AdmissionFault> {
    let Some(crate::ModeState::Played(state)) = world.mode else {
        return Err(AdmissionFault::WrongScope);
    };
    Ok((
        *state,
        world
            .video
            .and_then(crate::VideoState::into_room)
            .ok_or(AdmissionFault::WrongScope)?,
        world.cartridge,
        world.frame_clock.ok_or(AdmissionFault::WrongScope)?,
        world.progress.ok_or(AdmissionFault::WrongScope)?,
    ))
}

type Owners<'a> = (
    &'a mut played::State,
    &'a mut RoomVideo,
    Option<&'a mut front_end::Cartridge>,
    &'a mut played::frame::State,
    &'a mut Progress,
);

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
    (room, video, cartridge, clock, progress): Owners<'_>,
    cut: RoomCut<'_>,
    (content, rules): (&played::Content, &played::Rules),
) -> Result<RoomOutput, super::ProductionFault> {
    use super::{ProductionFault, Unsupported};
    let view = room.passage.room.entry.view.transform();
    let room_id = room.passage.room.id;
    let selected = cartridge.as_deref().and_then(front_end::Cartridge::started);
    let equipped = equipment_at_start(progress, selected);
    let before = *clock;
    let timing = cut.frame.passing.timing;
    let played_fault = |fault| ProductionFault::Unsupported(Unsupported::Played(fault));
    let mut output = room
        .step_with_picture_sinks(
            (video, clock, progress),
            cut.frame,
            (content, rules, cut.pictures),
        )
        .map_err(played_fault)?;
    if let Some(cartridge) = cartridge.filter(|_| timing.publishes()) {
        let receipt = cartridge.arrival_published(&content.cartridge_format);
        output.cartridge_work = Some(receipt.map_err(cartridge_fault).map_err(played_fault)?);
    }
    let publication = if timing.publishes() {
        Publication::Requested
    } else {
        Publication::Held
    };
    let reach = ReachCut {
        finished_before_work: FinishedPasses(before.finished_frames),
        status_bar_before_work: StatusBarFrames(before.count.0),
        publication,
    };
    let blackout_fault = |fault| ProductionFault::Unsupported(Unsupported::Blackout(fault));
    let blackout = match (
        &room.blackout,
        output.blackout_handoff.as_ref(),
        output.next_mode,
    ) {
        (None, Some(handoff), Some(front_end::Mode::Blackout)) => {
            let missing = || blackout_fault(super::blackout::Fault::OrdinaryHud);
            let language = cut.language.ok_or_else(missing)?;
            let name = data::assets::world::rooms::name(room_id).ok_or_else(missing)?;
            let [stock, _] = crate::exact::save_files::gear_words(&equipped);
            let ordinary = room
                .ordinary_hud((StatusBarStock(stock), RoomName(name.to_owned())))
                .ok_or_else(missing)?;
            let published_light = video.published_light();
            room.blackout = Some(
                LiveRoom::reached(
                    (room, video, *clock),
                    handoff,
                    (reach, cut.pictures.display),
                    (ordinary, language, published_light),
                )
                .map_err(blackout_fault)?,
            );
            None
        }
        (_, Some(_), _) => return Err(blackout_fault(super::blackout::Fault::State)),
        (Some(_), None, _) if timing.work_begun.began() => {
            let standing = StandingFrame::from_locked(&room.samus, room.camera.position(), view);
            room.advance_blackout(
                (video, *clock, progress),
                standing,
                (reach, cut.pictures.display),
            )
            .map_err(blackout_fault)?
        }
        (Some(live), None, _) if publication.requested() && live.pending_publication() => {
            room.publish_blackout((video, *clock), (reach, cut.pictures.display))
                .map_err(blackout_fault)?;
            None
        }
        (Some(_) | None, None, _) => None,
    };
    Ok(RoomOutput {
        room: output,
        blackout,
    })
}

const fn cartridge_fault(fault: front_end::Fault) -> played::Fault {
    if let front_end::Fault::Cartridge(fault) = fault {
        played::Fault::Cartridge(fault)
    } else {
        played::Fault::CartridgeReceipt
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

impl Deref for RoomAdmission {
    type Target = played::Content;

    fn deref(&self) -> &Self::Target {
        &self.content
    }
}

pub(super) fn validate(
    state: &played::State,
    video: &RoomVideo,
    content: &played::Content,
) -> Result<(), AdmissionFault> {
    use played::Fault;
    content.movement.validate()?;
    state
        .sender
        .check(&content.effect_bank)
        .map_err(Fault::Sound)
        .map_err(AdmissionFault::Played)?;
    if !video.video.valid_image() {
        return Err(AdmissionFault::Played(Fault::VideoMemory));
    }
    if let Some(warning) = state.station.actors.warning()
        && !matches!(&content.warning, Some(art) if art.accepts(warning))
    {
        return Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::WARNING_STATE,
        )));
    }
    let actors = &state.station.actors;
    if !state.station.accepts_shaft()
        || !actors.doors_admitted(&content.door_program)
        || !actors.vents_admitted(&content.vent_content.programs)
        || !actors.overlay_admitted(&content.overlay_program)
        || !actors.ridley_picture_admitted(&content.ridley)
        || !state
            .station
            .pad_and_cover
            .admitted_by(&content.pad_program)
    {
        return Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::STATION_STATE,
        )));
    }
    let Some(shaft) = &state.station.escape_shaft else {
        return Ok(());
    };
    if content
        .shaft_track
        .as_ref()
        .and_then(|track| track.get(shaft.rotation.next))
        .is_none()
    {
        return Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::SHAFT_CURSOR,
        )));
    }
    shaft
        .effects
        .validate(content.shaft_burst_art.as_ref())
        .map_err(AdmissionFault::Played)
}

#[cfg(test)]
mod equipment_tests {
    use super::{Progress, equipment_at_start};
    use crate::exact::save_files::{Format, gear_words};
    use ::save_files::{EncodedRun, SaveFormat, UnnamedParts};

    #[test]
    fn blackout_entry_takes_live_items_and_only_the_selected_unnamed_bits() {
        let mut progress = Progress::default();
        progress.inventory.items_switched_on[types::Item::VariaSuit] = true;
        progress.inventory.beams_switched_on[types::Beam::Ice] = true;
        let mut selected = Format::test_format().decode(&EncodedRun::zeroed());
        selected.profile.in_use.items[types::Item::SpringBall] = true;
        selected.profile.in_use.unnamed = UnnamedParts(1);
        selected.profile.owned.unnamed = UnnamedParts(2);
        let snapshot = equipment_at_start(&progress, Some(&selected));
        progress.inventory.items_switched_on[types::Item::VariaSuit] = false;
        let current = equipment_at_start(&progress, Some(&selected));
        let scoped = equipment_at_start(&progress, None);
        assert_eq!(gear_words(&snapshot), [0x11, 2]);
        assert_eq!(gear_words(&current), [0x10, 2]);
        assert_eq!(gear_words(&scoped), [0, 2]);
    }
}
