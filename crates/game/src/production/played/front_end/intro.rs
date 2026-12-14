use super::intro_actor::ActorReplies;
use super::{
    ActorFile, Actors, ActorsContent, Answers, Content, Fault, Screen, Sound, Stepped, finished,
};
use crate::production::played::intro::{self, EncounterReplies, PendingRoomCheckpoint, State};
use crate::production::scene_mode;
use scenes::intro::state::IntroStage;
use scenes::intro::{
    DiscoveryRequest, FightReply, FlashbackRequest, IntroEvent, IntroReport, Rules,
};
use scenes::menu::FrameEnd;
use sound::MusicReply;
use types::options::Settings;
use types::{ControllerButton, Set};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IntroTiming {
    #[default]
    Unspecified,
    SettingUpFight,
    SettingUpDiscovery,
    ClearingText,
    PreparingReturn,
    FinalisingSprites,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayingIntro {
    pub scene: State,
    pub actors: Actors,
    pending: Option<Pending>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Pending {
    Opening(Box<(State, IntroReport)>),
    Fight {
        pressed: Set<ControllerButton>,
        music: MusicReply,
    },
    Discovery(Box<PendingRoomCheckpoint>),
    SpriteCommit,
    BeforeRoom {
        pressed: Set<ControllerButton>,
        music: MusicReply,
    },
}

impl PlayingIntro {
    pub(super) fn begin(scene: State, file: ActorFile, settings: Settings) -> Self {
        Self {
            scene,
            actors: Actors::waiting(file, settings),
            pending: None,
        }
    }

    fn begin_opening(
        &mut self,
        pressed: Set<ControllerButton>,
        music: &MusicReply,
        content: &Content,
        rules: Rules,
    ) -> Result<(), intro::Fault> {
        let mut scene = self.scene.clone();
        let report = intro::play_work_frame(
            &mut scene,
            pressed.values().any(|&down| down),
            music,
            &content.intro,
            rules,
            |_| Ok(FightReply::Fighting),
        )?;
        self.equipment(&report)?;
        self.pending = Some(Pending::Opening(Box::new((scene, report))));
        Ok(())
    }

    fn equipment(&mut self, report: &IntroReport) -> Result<(), intro::Fault> {
        for event in &report.events {
            if let IntroEvent::EquipmentSet(equipment) = event {
                self.actors.equip(*equipment)?;
            }
        }
        Ok(())
    }

    fn interrupt(
        &mut self,
        pressed: Set<ControllerButton>,
        music: MusicReply,
        content: &Content,
        rules: Rules,
        timing: IntroTiming,
    ) -> Result<(), intro::Fault> {
        if self.pending.is_some() {
            return Ok(());
        }
        if self.scene.intro.stage == IntroStage::Begins {
            return self.begin_opening(pressed, &music, content, rules);
        }
        if timing == IntroTiming::SettingUpDiscovery {
            let (pending, report) = intro::interrupt_work_frame(
                self.scene.clone(),
                pressed.values().any(|&down| down),
                &music,
                &content.intro,
                rules,
            )?;
            if !report
                .events
                .contains(&IntroEvent::Discovery(DiscoveryRequest::StartDiscovery))
            {
                return Err(intro::Fault::IntroTiming);
            }
            self.actors.start_discovery(actors_content(content)?)?;
            self.scene = pending.state().clone();
            self.pending = Some(Pending::Discovery(Box::new(pending.checkpoint())));
            return Ok(());
        }
        if self.scene.intro.stage == IntroStage::PageOneWaits && pressed.values().any(|&down| down)
        {
            let mut preview = self.scene.intro.clone();
            let frame =
                scenes::intro::begin_frame(&mut preview, true, &music, &content.intro, rules);
            if frame
                .requests()
                .any(|request| request == FlashbackRequest::StartZebesFight)
            {
                if timing != IntroTiming::SettingUpFight {
                    return Err(intro::Fault::IntroTiming);
                }
                self.actors
                    .start(frame.state().height, actors_content(content)?)?;
                self.pending = Some(Pending::Fight { pressed, music });
            }
        }
        Ok(())
    }

    fn finish(
        &mut self,
        pressed: Set<ControllerButton>,
        music: MusicReply,
        count: u16,
        content: &Content,
        rules: Rules,
        replies: ActorReplies,
    ) -> Result<(IntroReport, Vec<Sound>), intro::Fault> {
        let parity = crate::production::played::frame::parity(count);
        let (pressed, music, installed) = match self.pending.take() {
            Some(Pending::Opening(completed)) => {
                let (scene, report) = *completed;
                self.scene = scene;
                return Ok((report, Vec::new()));
            }
            Some(Pending::Discovery(saved)) => {
                let pending = intro::PendingRoom::restore(*saved);
                let discovery = self.actors.discovery_turn(
                    pending.state().intro.dissolve,
                    false,
                    parity,
                    replies,
                    actors_content(content)?,
                )?;
                let (scene, report) = pending.resume(
                    &content.intro,
                    rules,
                    EncounterReplies {
                        discovery: discovery.reply,
                        ..EncounterReplies::QUIET
                    },
                );
                self.scene = scene;
                return Ok((report, discovery.sounds));
            }
            Some(Pending::Fight { pressed, music }) => (pressed, music, true),
            Some(Pending::BeforeRoom { pressed, music }) => (pressed, music, false),
            Some(Pending::SpriteCommit) => return Err(intro::Fault::IntroTiming),
            None => (pressed, music, false),
        };
        let actors = &mut self.actors;
        let mut flash = None;
        let mut sounds = Vec::new();
        let report = intro::play_scene_frame(
            &mut self.scene,
            pressed.values().any(|&down| down),
            &music,
            &content.intro,
            rules,
            |frame| {
                if !installed
                    && frame
                        .requests()
                        .any(|request| request == FlashbackRequest::StartZebesFight)
                {
                    actors.start(frame.state().height, actors_content(content)?)?;
                }
                if frame
                    .discovery_requests()
                    .any(|request| request == DiscoveryRequest::StartDiscovery)
                {
                    actors.start_discovery(actors_content(content)?)?;
                }
                if actors.discovery.is_some() {
                    let closes = frame
                        .discovery_requests()
                        .any(|request| request == DiscoveryRequest::FinishDiscovery);
                    let discovery = actors.discovery_turn(
                        frame.state().dissolve,
                        closes,
                        parity,
                        replies,
                        actors_content(content)?,
                    )?;
                    sounds = discovery.sounds;
                    return Ok(EncounterReplies {
                        discovery: discovery.reply,
                        ..EncounterReplies::QUIET
                    });
                }
                if actors.battle.is_none() {
                    return Ok(EncounterReplies::QUIET);
                }
                let battle =
                    actors.turn(frame, parity, pressed, replies, actors_content(content)?)?;
                flash = battle.flash;
                sounds = battle.sounds;
                Ok(EncounterReplies {
                    fight: battle.reply,
                    ..EncounterReplies::QUIET
                })
            },
        )?;
        if let Some(flash) = flash {
            super::super::flashback::publish_flash(&mut self.scene.colours, flash);
        }
        self.equipment(&report)?;
        Ok((report, sounds))
    }
}

fn heard(answers: &impl Answers) -> Result<MusicReply, Fault> {
    answers
        .music()
        .ok_or(Fault::Intro(intro::Fault::UnobservedMusic))
}

fn actors_content(content: &Content) -> Result<&ActorsContent, intro::Fault> {
    content.actors.as_ref().ok_or(intro::Fault::ZebesFightRoom)
}

pub(super) fn step(
    mut state: PlayingIntro,
    work: FrameEnd,
    count: u16,
    rules: Rules,
    content: &Content,
    answers: &impl Answers,
) -> Result<Stepped, Fault> {
    let before = state.scene.intro.stage;
    let mut drawn = finished(work);
    let report = match work {
        FrameEnd::NoneFinished if state.pending.is_some() => None,
        FrameEnd::NoneFinished
            if state.actors.battle.is_some()
                && answers.intro_timing() != IntroTiming::SettingUpDiscovery =>
        {
            let pressed = answers.pending_buttons();
            let music = heard(answers)?;
            match answers.intro_timing() {
                IntroTiming::FinalisingSprites => {
                    let report = state
                        .finish(
                            pressed,
                            music,
                            count,
                            content,
                            rules,
                            (answers.sounds_waiting(), answers.hurt()),
                        )
                        .map_err(Fault::Intro)?;
                    state.pending = Some(Pending::SpriteCommit);
                    drawn = 1;
                    Some(report)
                }
                IntroTiming::ClearingText | IntroTiming::PreparingReturn => {
                    state.pending = Some(Pending::BeforeRoom { pressed, music });
                    drawn = 1;
                    None
                }
                IntroTiming::SettingUpFight
                | IntroTiming::SettingUpDiscovery
                | IntroTiming::Unspecified => {
                    return Err(Fault::Intro(intro::Fault::IntroTiming));
                }
            }
        }
        FrameEnd::NoneFinished
            if state.actors.discovery.as_ref().is_some_and(|discovery| {
                super::super::discovery::room_continues(discovery.encounter())
            }) =>
        {
            state.pending = Some(Pending::BeforeRoom {
                pressed: answers.pending_buttons(),
                music: heard(answers)?,
            });
            drawn = 1;
            None
        }
        FrameEnd::NoneFinished => {
            state
                .interrupt(
                    answers.pending_buttons(),
                    heard(answers)?,
                    content,
                    rules,
                    answers.intro_timing(),
                )
                .map_err(Fault::Intro)?;
            drawn = u16::from(state.pending.is_some());
            None
        }
        FrameEnd::OneFinished(_) if state.pending == Some(Pending::SpriteCommit) => {
            state.pending = None;
            drawn = 0;
            None
        }
        FrameEnd::OneFinished(pressed) => {
            drawn = u16::from(state.pending.is_none());
            Some(
                state
                    .finish(
                        pressed,
                        heard(answers)?,
                        count,
                        content,
                        rules,
                        (answers.sounds_waiting(), answers.hurt()),
                    )
                    .map_err(Fault::Intro)?,
            )
        }
        FrameEnd::TwoFinished(_) => return Err(Fault::TwoFinished),
    };
    let finished = finished(work);
    let end = scene_mode::intro_end(before, report.as_ref().map(|(report, _)| report));
    Ok(Stepped {
        screen: Screen::Intro(Box::new(state)),
        finished,
        drawn,
        sounds: sounds(report),
        end,
    })
}

fn sounds(report: Option<(IntroReport, Vec<Sound>)>) -> Vec<Sound> {
    report
        .into_iter()
        .flat_map(|(report, room_sounds)| {
            let clicks = report
                .events
                .into_iter()
                .filter(|event| *event == IntroEvent::Click)
                .map(|_| Sound::IntroClick);
            report
                .music
                .into_iter()
                .map(Sound::Music)
                .chain(room_sounds)
                .chain(clicks)
        })
        .collect()
}
