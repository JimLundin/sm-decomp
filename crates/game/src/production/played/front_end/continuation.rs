use super::{Actors, ActorsContent, FrameClock, PlayingIntro, Screen, Screens, State};
use super::{Cartridge, CartridgeFrame, Content, Fault, FrameInput, FrameReport, Rules};
use crate::exact::save_files::Format;
use crate::state::video::Video;
use flow::modes::{OpeningMusicState, SavedOpeningMusicState};
use serde::{Deserialize, Serialize};
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CheckpointContent {
    pub scenes: Content,
    pub format: Format,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Continuation<Opening> {
    pub state: State<Opening>,
}

pub struct Machine<'a> {
    pub video: &'a mut Video,
    pub cartridge: &'a mut Cartridge,
    pub clock: &'a mut Option<FrameClock>,
}

#[derive(Clone, Copy)]
pub struct CheckpointScope<'a> {
    pub content: &'a CheckpointContent,
    pub rules: &'a Rules,
}

#[derive(Clone, Copy, Debug)]
pub struct Cut<'a> {
    pub end: FrameInput,
    pub in_flight: Set<ControllerButton>,
    pub intro: flow::modes::IntroCutTiming<'a>,
}

impl Continuation<SavedOpeningMusicState> {
    pub(crate) fn restore_music(
        self,
        content: &CheckpointContent,
    ) -> Result<Continuation<OpeningMusicState>, Fault> {
        let state = match self.state {
            State::PowerOn(boot) => State::PowerOn(boot),
            State::Screens(Screens {
                screen,
                opening,
                enemy_staging,
            }) => State::Screens(Screens {
                screen,
                opening: opening
                    .restore(&content.scenes.music)
                    .map_err(Fault::Opening)?,
                enemy_staging,
            }),
        };
        Ok(Continuation { state })
    }
}

impl Continuation<OpeningMusicState> {
    pub(in crate::production) const fn has_clock(&self, clock: Option<FrameClock>) -> bool {
        matches!(self.state, State::Screens(_)) == clock.is_some()
    }

    pub(in crate::production) fn validate(
        &self,
        video: Option<&Video>,
        content: &CheckpointContent,
        boot: scenes::boot::Rules,
    ) -> Result<(), Fault> {
        if !Video::has_valid_image(video)
            || matches!(content.scenes.actors.as_ref(), Some(art) if !art.encounter.scene.can_accept_brain())
        {
            Err(Fault::CheckpointContent)
        } else {
            match &self.state {
                State::PowerOn(state) => validate_power_on(boot, state),
                State::Screens(screens) => screens.validate(&content.scenes),
            }
        }
    }

    pub(crate) fn reattach(&mut self, content: &CheckpointContent) -> Result<(), Fault> {
        match &mut self.state {
            State::Screens(Screens {
                screen: Screen::Intro(intro),
                ..
            }) => reattach_intro(intro, content),
            State::Screens(_) | State::PowerOn(_) => Ok(()),
        }
    }

    pub fn advance(
        &mut self,
        Machine {
            video: _,
            cartridge,
            clock,
        }: Machine<'_>,
        CheckpointScope { content, rules }: CheckpointScope<'_>,
        cut: Cut<'_>,
    ) -> Result<FrameReport, Fault> {
        self.state.cartridge_step(
            cartridge,
            clock,
            &CartridgeFrame {
                end: cut.end,
                in_flight: cut.in_flight,
                rules,
                content: &content.scenes,
                intro: cut.intro,
                format: &content.format,
            },
        )
    }
}

impl Screens<OpeningMusicState> {
    fn validate(&self, content: &Content) -> Result<(), Fault> {
        self.opening
            .validate(self.recipient().mode(), &content.music)
            .map_err(Fault::Opening)?;
        match &self.screen {
            Screen::Intro(intro) => intro.validate(&self.opening, content.actors.as_ref()),
            Screen::SavedArrival(entry) => validate_saved_arrival(entry),
            Screen::Title(_) | Screen::FileSelect(_) | Screen::Options(_) => Ok(()),
        }
    }
}

impl PlayingIntro {
    fn validate(
        &self,
        opening: &OpeningMusicState,
        art: Option<&ActorsContent>,
    ) -> Result<(), Fault> {
        if opening.pending_end() == Some(flow::modes::ModeEnd::IntroFinished)
            && self.scene.intro.stage != scenes::intro::state::IntroStage::Done
        {
            Err(Fault::CheckpointContent)
        } else {
            self.actors.validate(art)
        }
    }
}

impl Actors {
    fn validate(&self, art: Option<&ActorsContent>) -> Result<(), Fault> {
        if self.rooms.is_none() && self.battle.is_none() && self.discovery.is_none() {
            Ok(())
        } else {
            self.validate_content(art.ok_or(Fault::CheckpointContent)?)
        }
    }

    fn validate_content(&self, content: &ActorsContent) -> Result<(), Fault> {
        if matches!(self.battle.as_ref(), Some(battle) if !content.pad.can_accept_phase(battle.playback.phase())
                || !scenes::flashback::can_admit(&battle.encounter, &content.encounter.scene))
        {
            Err(Fault::CheckpointContent)
        } else {
            self.validate_discovery(content)
        }
    }

    fn validate_discovery(&self, content: &ActorsContent) -> Result<(), Fault> {
        match &self.discovery {
            Some(encounter) => validate_encounter(encounter, content),
            None => Ok(()),
        }
    }
}

const fn validate_power_on(
    boot: scenes::boot::Rules,
    state: &scenes::boot::PowerOnState,
) -> Result<(), Fault> {
    if boot.can_admit_position(state.position) {
        Ok(())
    } else {
        Err(Fault::CheckpointContent)
    }
}

fn validate_saved_arrival(entry: &scenes::arrival::SavedArrival) -> Result<(), Fault> {
    if entry.can_begin() {
        Ok(())
    } else {
        Err(Fault::CheckpointContent)
    }
}

fn reattach_intro(intro: &mut PlayingIntro, content: &CheckpointContent) -> Result<(), Fault> {
    match &mut intro.actors.rooms {
        Some(room) => {
            let actors = content
                .scenes
                .actors
                .as_ref()
                .ok_or(Fault::CheckpointContent)?;
            room.restore_movement(&actors.room.rooms)
                .map_err(|fault| Fault::Intro(super::super::intro::Fault::IntroRoom(fault)))
        }
        None => Ok(()),
    }
}

fn validate_encounter(
    encounter: &super::DiscoveryRoom,
    content: &ActorsContent,
) -> Result<(), Fault> {
    if !encounter.can_accept_playback(&content.pad)
        || !matches!(content.discovery.as_ref(), Some(discovery) if discovery.can_accept_state(encounter.encounter()))
    {
        Err(Fault::CheckpointContent)
    } else {
        Ok(())
    }
}
