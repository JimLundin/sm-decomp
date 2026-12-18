use super::{Cartridge, CartridgeFrame, Content, Fault, FrameInput, FrameReport, Platform, Rules};
use super::{Screen, Screens, State};
use crate::exact::save_files::Format;
use crate::state::video::{VRAM_WORDS, Video};
use serde::{Deserialize, Serialize};
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CheckpointContent {
    pub scenes: Content,
    pub format: Format,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Continuation {
    pub state: State,
    pub cartridge: Cartridge,
    pub video: Option<Box<Video>>,
}

pub struct Cut<'a> {
    pub end: FrameInput,
    pub in_flight: Set<ControllerButton>,
    pub platform: &'a dyn Platform,
}

impl Continuation {
    pub(in crate::production) fn validate(&self, content: &CheckpointContent) -> Result<(), Fault> {
        if self
            .video
            .as_ref()
            .is_some_and(|video| video.memory.vram.len() != VRAM_WORDS)
        {
            return Err(Fault::CheckpointContent);
        }
        let State::Screens(Screens {
            screen: Screen::Intro(intro),
            ..
        }) = &self.state
        else {
            return Ok(());
        };
        let actors = &intro.actors;
        if actors.rooms.is_none() && actors.battle.is_none() && actors.discovery.is_none() {
            return Ok(());
        }
        let art = content
            .scenes
            .actors
            .as_ref()
            .ok_or(Fault::CheckpointContent)?;
        if actors
            .battle
            .as_ref()
            .is_some_and(|battle| !art.pad.accepts_phase(battle.playback.phase()))
            || actors
                .discovery
                .as_ref()
                .is_some_and(|encounter| !encounter.accepts_playback(&art.pad))
        {
            return Err(Fault::CheckpointContent);
        }
        Ok(())
    }

    pub(crate) fn reattach(&mut self, content: &CheckpointContent) -> Result<(), Fault> {
        if let State::Screens(Screens {
            screen: Screen::Intro(intro),
            ..
        }) = &mut self.state
            && let Some(room) = &mut intro.actors.rooms
        {
            let actors = content
                .scenes
                .actors
                .as_ref()
                .ok_or(Fault::CheckpointContent)?;
            room.restore_movement(&actors.room.rooms)
                .map_err(|fault| Fault::Intro(super::super::intro::Fault::IntroRoom(fault)))?;
        }
        Ok(())
    }

    pub fn advance(
        &mut self,
        content: &CheckpointContent,
        rules: &Rules,
        cut: Cut<'_>,
    ) -> Result<FrameReport, Fault> {
        self.state.step_with_cartridge_report(
            &mut self.cartridge,
            &content.format,
            &CartridgeFrame {
                end: cut.end,
                in_flight: cut.in_flight,
                rules,
                content: &content.scenes,
                platform: cut.platform,
            },
        )
    }
}
