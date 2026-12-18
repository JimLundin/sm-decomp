use super::played::room_video::RoomVideo;
use super::{
    AdmissionFault, Content, Context, Identity, Production, ProductionContent, ProductionRules,
    Rules, SavedProduction, SceneContent, played,
};
use crate::production::played::station::ActorFault;
use played::front_end;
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

    pub fn advance(
        &self,
        owners: (
            &mut played::State,
            &mut RoomVideo,
            Option<&mut front_end::Cartridge>,
            &mut played::frame::State,
            &mut Progress,
        ),
        frame: played::Frame<'_>,
    ) -> Result<played::Outputs, played::Fault> {
        advance(owners, frame, &self.content, &self.rules)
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
        let context = Context {
            content: context_content(Arc::clone(&self.content)),
            rules: context_rules(Arc::clone(&self.rules)),
            identity: self.identity,
        };
        let world = Production::restore_admitted(saved, &context)?;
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
}

pub(super) fn advance(
    (state, video, cartridge, clock, progress): (
        &mut played::State,
        &mut RoomVideo,
        Option<&mut front_end::Cartridge>,
        &mut played::frame::State,
        &mut Progress,
    ),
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
