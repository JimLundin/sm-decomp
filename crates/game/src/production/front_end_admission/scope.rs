use super::front_end;
use crate::production::{
    AdmissionFault, Bus, Context, FrameInput, Production, ProductionFault, SceneContent,
    SceneFrame, SceneOutputs, Unsupported, played, scope::Carried, systems::Admitted,
};
use crate::state::video::Video;
use crate::{ModeState, State, VideoState};
use flow::modes::{OpeningMusicState, SavedOpeningMusic};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::production) struct Snapshot<Music> {
    pub front: Box<front_end::Continuation<Music>>,
    pub video: Box<Video>,
    pub cartridge: Box<front_end::Cartridge>,
    pub clock: Option<played::frame::State>,
    pub carried: Carried,
    pub progress: Option<session::progress::Progress>,
    pub projectiles: Option<Box<projectiles::State>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::production) struct Opening {
    pub snapshot: Snapshot<OpeningMusicState>,
    pub turn: crate::production::systems::SceneProgress,
    pub content: Arc<front_end::CheckpointContent>,
    pub rules: front_end::OpeningRules,
}

impl Snapshot<OpeningMusicState> {
    pub(in crate::production) fn from_scene(
        world: State<OpeningMusicState>,
    ) -> Result<Self, AdmissionFault> {
        let State {
            mode: Some(ModeState::FrontEnd(front)),
            video: picture,
            cartridge: Some(cartridge),
            frame_clock: clock,
            progress,
            projectiles,
            movement,
            appearance,
            camera,
            audio,
            figure: None,
        } = world
        else {
            return Err(AdmissionFault::WrongScope);
        };
        let video = picture
            .and_then(VideoState::into_platform)
            .ok_or(AdmissionFault::FrontEnd(
                front_end::Fault::CheckpointContent,
            ))?;
        Ok(Self {
            front,
            video,
            cartridge,
            clock,
            progress,
            projectiles,
            carried: Carried {
                movement,
                appearance,
                camera,
                audio,
            },
        })
    }

    pub(in crate::production) fn handoff(
        &self,
        mode: ModeState<OpeningMusicState>,
    ) -> State<OpeningMusicState> {
        self.with_platform(mode, self.video.clone(), self.cartridge.clone())
    }

    pub(in crate::production) fn with_platform(
        &self,
        mode: ModeState<OpeningMusicState>,
        video: Box<Video>,
        cartridge: Box<front_end::Cartridge>,
    ) -> State<OpeningMusicState> {
        State {
            mode: Some(mode),
            movement: self.carried.movement,
            appearance: self.carried.appearance,
            camera: self.carried.camera,
            audio: self.carried.audio.clone(),
            progress: self.progress.clone(),
            projectiles: self.projectiles.clone(),
            frame_clock: self.clock,
            video: Some(VideoState::Platform(video)),
            cartridge: Some(cartridge),
            figure: None,
        }
    }

    pub(in crate::production) fn admit(
        mut self,
        inputs: &mut Context,
        selection: crate::production::Selection,
    ) -> Result<Admitted, AdmissionFault> {
        let (Some(SceneContent::FrontEnd(content)), Some(screens)) =
            (inputs.content.scene.take(), inputs.rules.front_end.take())
        else {
            return Err(AdmissionFault::WrongScope);
        };
        if !self.front.has_clock(self.clock) {
            return Err(AdmissionFault::WrongScope);
        }
        self.front
            .validate(Some(&self.video), &content, screens.power_on)
            .map_err(AdmissionFault::FrontEnd)?;
        Ok(Admitted::FrontEnd(Box::new(Opening {
            turn: crate::production::systems::SceneProgress::take(selection, &mut self.progress)?,
            snapshot: self,
            content: Arc::from(content),
            rules: front_end::OpeningRules {
                screens,
                flashback: inputs.rules.flashback,
            },
        })))
    }
}

impl Snapshot<SavedOpeningMusic> {
    pub(in crate::production) fn restore(
        bytes: &canonical::CheckpointBytes,
        content: &front_end::CheckpointContent,
    ) -> Result<Snapshot<OpeningMusicState>, AdmissionFault> {
        let Self {
            front,
            video,
            cartridge,
            clock,
            carried,
            progress,
            projectiles,
        } = canonical::from_bytes(bytes).map_err(AdmissionFault::Checkpoint)?;
        let mut restored = front
            .restore_music(content)
            .map_err(AdmissionFault::FrontEnd)?;
        restored
            .reattach(content)
            .map_err(AdmissionFault::FrontEnd)?;
        Ok(Snapshot {
            front: Box::new(restored),
            video,
            cartridge,
            clock,
            carried,
            progress,
            projectiles,
        })
    }
}

impl Snapshot<OpeningMusicState> {
    fn advance(
        &mut self,
        scope: front_end::CheckpointScope<'_>,
        cut: front_end::Cut,
    ) -> Result<front_end::FrameReport, front_end::Fault> {
        let front_end::ClockedReport { report, clock } = self.front.advance(
            front_end::Machine {
                video: &mut self.video,
                cartridge: &mut self.cartridge,
                clock: self.clock,
            },
            scope,
            cut,
        )?;
        self.clock = clock;
        Ok(report)
    }
}

impl Opening {
    pub(in crate::production) fn save(
        &self,
    ) -> Result<canonical::CheckpointBytes, canonical::EncodeError> {
        match &self.turn {
            crate::production::systems::SceneProgress::Alone => {
                canonical::try_to_bytes(&self.snapshot)
            }
            crate::production::systems::SceneProgress::WithProgress(_) => {
                let mut world = self
                    .snapshot
                    .handoff(ModeState::FrontEnd(self.snapshot.front.clone()));
                self.turn.restore(&mut world);
                crate::exact::checkpoint::save_world(&world)
            }
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        input: FrameInput<'_>,
        rules: &crate::production::Rules,
    ) -> Result<Bus, ProductionFault> {
        let bus = self.turn.advance(rules, input)?;
        let SceneFrame::FrontEnd(cut) = input.scene_only()? else {
            return Err(ProductionFault::WrongScope);
        };
        let scope = front_end::CheckpointScope {
            content: &self.content,
            rules: &self.rules,
        };
        let report = self
            .snapshot
            .advance(scope, cut)
            .map_err(|fault| ProductionFault::Unsupported(Unsupported::FrontEnd(fault)))?;
        Ok(Bus {
            scene: Some(SceneOutputs::FrontEnd(Box::new(report))),
            ..bus
        })
    }
}

impl Production {
    pub(in crate::production) fn opening(&self) -> Option<&Opening> {
        let Admitted::FrontEnd(opening) = &self.admitted else {
            return None;
        };
        Some(opening)
    }

    #[must_use]
    pub fn front_end_content(&self) -> Option<&front_end::CheckpointContent> {
        if let Some(opening) = self.opening() {
            return Some(&opening.content);
        }
        let SceneContent::FrontEnd(content) = self.content().scene.as_ref()? else {
            return None;
        };
        Some(content)
    }
}
