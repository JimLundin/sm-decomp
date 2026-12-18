use super::played::room_video::RoomVideo;
use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    Rules, SavedProduction, SceneContent, played,
};
use crate::production::blackout::{LiveRoom, Publication, ReachCut, ReadyForBlank, StandingFrame};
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
    pub arrival: Option<(&'a (StatusBarStock, RoomName), types::options::Language)>,
}

impl<'a> From<played::Frame<'a>> for RoomCut<'a> {
    fn from(frame: played::Frame<'a>) -> Self {
        Self {
            frame,
            arrival: None,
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
    pub fn new(
        (state, video): (&played::State, &RoomVideo),
        content: played::Content,
        rules: played::Rules,
    ) -> Result<Self, AdmissionFault> {
        validate(state, video, &content)?;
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
        let (state, video, cartridge, clock, progress) = snapshot;
        let world = crate::State {
            mode: Some(crate::ModeState::Played(Box::new(state))),
            video: Some(crate::VideoState::Room(video)),
            cartridge,
            frame_clock: Some(clock),
            progress: Some(progress),
            ..crate::State::default()
        };
        let selection = super::Selection::from_fn(|system| system == super::System::Scene);
        let context = self.context();
        super::systems::validate(&world, selection, &context.content, &context.rules)?;
        Ok(Production {
            state: Box::new(world),
            selection,
            context: Arc::new(context),
        })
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
            &crate::State {
                mode: Some(crate::ModeState::Played(Box::new(state.clone()))),
                video: Some(crate::VideoState::Room(Box::new(video.clone()))),
                cartridge: cartridge.cloned().map(Box::new),
                frame_clock: Some(clock),
                progress: Some(progress.clone()),
                ..crate::State::default()
            },
            self.identity,
        )
    }

    pub fn restore(&self, saved: &SavedProduction) -> Result<RoomSnapshot, AdmissionFault> {
        let world = Production::restore_admitted(saved, &self.context())?;
        room_snapshot(*world)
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

pub(super) fn advance_room(
    (room, video, cartridge, clock, progress): Owners<'_>,
    cut: RoomCut<'_>,
    (content, rules): (&played::Content, &played::Rules),
) -> Result<RoomOutput, super::ProductionFault> {
    use super::{ProductionFault, Unsupported};
    let view = room.passage.room.entry.view.transform();
    let before = *clock;
    let timing = cut.frame.passing.timing;
    let output = advance(
        (room, video, cartridge, clock, progress),
        cut.frame,
        content,
        rules,
    )
    .map_err(|fault| ProductionFault::Unsupported(Unsupported::Played(fault)))?;
    let publication = if timing.publishes() {
        Publication::Requested
    } else {
        Publication::Held
    };
    let blackout_fault = |fault| ProductionFault::Unsupported(Unsupported::Blackout(fault));
    let blackout = match (
        &room.blackout,
        output.blackout_handoff.as_ref(),
        output.next_mode,
    ) {
        (None, Some(handoff), Some(front_end::Mode::Blackout)) => {
            let (hud, language) = cut
                .arrival
                .ok_or_else(|| blackout_fault(super::blackout::Fault::OrdinaryHud))?;
            let ordinary = room
                .ordinary_hud(hud.clone())
                .ok_or_else(|| blackout_fault(super::blackout::Fault::OrdinaryHud))?;
            let reach = ReachCut {
                finished_before_work: FinishedPasses(before.finished_frames),
                status_bar_before_work: StatusBarFrames(before.count.0),
                publication,
            };
            room.blackout = Some(
                LiveRoom::reached((room, video, *clock), handoff, reach, (ordinary, language))
                    .map_err(blackout_fault)?,
            );
            None
        }
        (_, Some(_), _) => return Err(blackout_fault(super::blackout::Fault::State)),
        (Some(_), None, _) if timing.work_begun.began() => {
            let standing = StandingFrame::from_locked(&room.samus, room.camera.position(), view);
            room.advance_blackout((video, *clock, progress), standing, publication)
                .map_err(blackout_fault)?
        }
        (Some(live), None, _) if publication.requested() && live.pending_publication() => {
            room.publish_blackout((video, *clock))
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

fn advance(
    (state, video, cartridge, clock, progress): Owners<'_>,
    frame: played::Frame<'_>,
    content: &played::Content,
    rules: &played::Rules,
) -> Result<played::Outputs, played::Fault> {
    let output = state.step((video, clock, progress), frame, (content, rules))?;
    if let Some(cartridge) = cartridge.filter(|_| frame.passing.timing.publishes()) {
        cartridge
            .frame_end(
                &content.cartridge_format,
                ::save_files::FrameOfWork::Arrival,
                scenes::cut::CutEnd::Finished,
            )
            .map_err(cartridge_fault)?;
    }
    Ok(output)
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
    if !video.video.has_vram() {
        return Err(AdmissionFault::Played(Fault::VideoMemory));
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
    if shaft.actor_clocks.vents.len() != shaft.vents.len() {
        return Err(AdmissionFault::Played(Fault::Actor(
            ActorFault::SHAFT_VENT_CLOCKS,
        )));
    }
    shaft
        .effects
        .validate(content.shaft_burst_art.as_ref())
        .map_err(AdmissionFault::Played)
}
