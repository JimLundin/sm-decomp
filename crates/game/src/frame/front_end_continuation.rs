use super::{Cartridge, CartridgeFrame, Content, Fault, FrameInput, FrameReport, Platform, Rules};
use super::{FrameClock, Screen, Screens, State};
use crate::exact::save_files::Format;
use crate::state::video::Video;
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
}

#[derive(Clone, Copy)]
pub struct Cut<'a> {
    pub end: FrameInput,
    pub in_flight: Set<ControllerButton>,
    pub platform: &'a dyn Platform,
}

impl std::fmt::Debug for Cut<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cut")
            .field("end", &self.end)
            .field("in_flight", &self.in_flight)
            .finish_non_exhaustive()
    }
}

impl Continuation {
    pub(in crate::production) const fn has_clock(&self, clock: Option<FrameClock>) -> bool {
        matches!(self.state, State::Screens(_)) == clock.is_some()
    }

    pub(in crate::production) fn validate(
        &self,
        video: Option<&Video>,
        content: &CheckpointContent,
        boot: scenes::boot::Rules,
    ) -> Result<(), Fault> {
        if !Video::has_valid_image(video) {
            return Err(Fault::CheckpointContent);
        }
        let screens = match &self.state {
            State::PowerOn(state) if boot.admits_position(state.position) => return Ok(()),
            State::PowerOn(_) => return Err(Fault::CheckpointContent),
            State::Screens(screens) => screens,
        };
        screens
            .opening
            .validate(screens.recipient().mode(), &content.scenes.music)
            .map_err(Fault::Opening)?;
        let intro = match &screens.screen {
            Screen::Intro(intro) => intro,
            Screen::SavedArrival(entry) if !entry.can_begin() => {
                return Err(Fault::CheckpointContent);
            }
            Screen::Title(_)
            | Screen::FileSelect(_)
            | Screen::Options(_)
            | Screen::SavedArrival(_) => {
                return Ok(());
            }
        };
        if screens.opening.pending_end() == Some(flow::modes::ModeEnd::IntroFinished)
            && intro.scene.intro.stage != scenes::intro::state::IntroStage::Done
        {
            return Err(Fault::CheckpointContent);
        }
        let actors = &intro.actors;
        if actors.rooms.is_none() && actors.battle.is_none() && actors.discovery.is_none() {
            return Ok(());
        }
        let art = content
            .scenes
            .actors
            .as_ref()
            .ok_or(Fault::CheckpointContent)?;
        if matches!(&actors.battle, Some(battle) if !art.pad.accepts_phase(battle.playback.phase())
                || !scenes::flashback::admits(&battle.encounter, &art.encounter.programs))
            || matches!(&actors.discovery, Some(encounter) if !encounter.accepts_playback(&art.pad))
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
        (video, cartridge, clock): (&mut Video, &mut Cartridge, &mut Option<FrameClock>),
        (content, rules): (&CheckpointContent, &Rules),
        cut: Cut<'_>,
    ) -> Result<FrameReport, Fault> {
        let first_oam_dma = matches!(self.state, State::PowerOn(_))
            && matches!(cut.end.work, scenes::menu::FrameEnd::OneFinished(_));
        let report = self.state.step_with_cartridge_report(
            (cartridge, clock),
            &content.format,
            &CartridgeFrame {
                end: cut.end,
                in_flight: cut.in_flight,
                rules,
                content: &content.scenes,
                platform: cut.platform,
            },
        )?;
        if first_oam_dma {
            crate::exact::encode::dma::boot_oam(video);
        }
        Ok(report)
    }
}
