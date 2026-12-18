use super::intro_actor::{ActorBeat, SceneTurn};
use super::intro_discovery;
use super::{
    Actors, ActorsContent, Answers, Content, Fault, Screen, Session, Sound, Stepped, finished,
};
use crate::production::played::intro::{
    self, EncounterReplies, PendingRoomCheckpoint, Script, State,
};
use crate::production::scene_mode;
use scenes::intro::{
    DiscoveryRequest, FlashbackRequest, FrameAwaitingReply, IntroEvent, IntroReport,
};
use scenes::menu::FrameEnd;
use sound::MusicReply;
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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlayingIntro {
    pub scene: State,
    pub actors: Actors,
    pending: Option<Pending>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum FightStart {
    AtThisCut,
    AtPreviousCut,
}

const fn intro_script<'a>(context: &Session<'a>) -> Script<'a> {
    Script {
        content: &context.content.intro,
        rules: context.rules.intro,
    }
}

impl PlayingIntro {
    #[must_use]
    pub const fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn begin(scene: State, entry: &scenes::intro::HandOn) -> Self {
        Self {
            scene,
            actors: Actors::waiting(&entry.profile, entry.settings),
            pending: None,
        }
    }

    fn begin_opening(
        &mut self,
        pressed: Set<ControllerButton>,
        music: &MusicReply,
        script: Script<'_>,
    ) -> Result<(), intro::Fault> {
        let mut scene = self.scene.clone();
        let report = script.play(
            &mut scene,
            (pressed.values().any(|&down| down).into(), music),
            |_| Ok(EncounterReplies::QUIET),
        )?;
        self.equipment(&report)?;
        self.pending = Some(Pending::Opening(Box::new((scene, report))));
        Ok(())
    }

    fn equipment(&mut self, report: &IntroReport) -> Result<(), intro::Fault> {
        for equipment in report.equipment_changes() {
            self.actors.equip(equipment)?;
        }
        Ok(())
    }

    fn interrupt(
        &mut self,
        (pressed, music): (Set<ControllerButton>, MusicReply),
        context: &Session<'_>,
        timing: IntroTiming,
    ) -> Result<(), intro::Fault> {
        if self.pending.is_some() {
            return Ok(());
        }
        let script = intro_script(context);
        if self.scene.intro.stage.is_beginning() {
            return self.begin_opening(pressed, &music, script);
        }
        if timing == IntroTiming::SettingUpDiscovery {
            return self.interrupt_discovery((pressed, &music), script, context.content);
        }
        if !self.scene.intro.stage.awaits_page_one() || !pressed.values().any(|&down| down) {
            return Ok(());
        }
        let mut preview = self.scene.intro.clone();
        let frame = scenes::intro::begin_frame(
            &mut preview,
            scenes::intro::AdvancePress::Any,
            &music,
            scenes::intro::ScriptContext {
                content: script.content,
                rules: script.rules,
            },
        );
        if !frame
            .requests()
            .any(|request| request == FlashbackRequest::StartZebesFight)
        {
            return Ok(());
        }
        if timing != IntroTiming::SettingUpFight {
            return Err(intro::Fault::IntroTiming);
        }
        self.actors
            .start(frame.state().height, actors_content(context.content)?)?;
        self.pending = Some(Pending::Fight { pressed, music });
        Ok(())
    }

    fn interrupt_discovery(
        &mut self,
        (pressed, music): (Set<ControllerButton>, &MusicReply),
        script: Script<'_>,
        content: &Content,
    ) -> Result<(), intro::Fault> {
        let (pending, report) = script.interrupt(
            self.scene.clone(),
            pressed.values().any(|&down| down).into(),
            music,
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
        Ok(())
    }

    fn finish(
        &mut self,
        (pressed, music): (Set<ControllerButton>, MusicReply),
        beat: super::intro_actor::ActorBeat,
        context: &Session<'_>,
    ) -> Result<(IntroReport, Vec<Sound>), intro::Fault> {
        let script = intro_script(context);
        let assets = context.content;
        let (pressed, music, fight_start) = match self.pending.take() {
            Some(Pending::Opening(completed)) => {
                let (scene, report) = *completed;
                self.scene = scene;
                return Ok((report, Vec::new()));
            }
            Some(Pending::Discovery(saved)) => {
                let pending = intro::PendingRoom::restore(*saved);
                let discovery = self.actors.discovery_turn(
                    super::intro_discovery::Frame {
                        dissolve: pending.state().intro.dissolve,
                        finish: None,
                        parity: beat.parity,
                    },
                    beat,
                    actors_content(assets)?,
                )?;
                let (scene, report) = pending.resume(
                    script.content,
                    script.rules,
                    EncounterReplies {
                        discovery: discovery.reply,
                        ..EncounterReplies::QUIET
                    },
                );
                self.scene = scene;
                return Ok((report, discovery.sounds));
            }
            Some(Pending::Fight { pressed, music }) => (pressed, music, FightStart::AtPreviousCut),
            Some(Pending::BeforeRoom { pressed, music }) => (pressed, music, FightStart::AtThisCut),
            Some(Pending::SpriteCommit) => return Err(intro::Fault::IntroTiming),
            None => (pressed, music, FightStart::AtThisCut),
        };
        let actors = &mut self.actors;
        let mut flash = None;
        let mut sounds = Vec::new();
        let report = script.play(
            &mut self.scene,
            (pressed.values().any(|&down| down).into(), &music),
            |frame| {
                let (replies, next_flash, next_sounds) =
                    actors.scene_turn(frame, (pressed, beat), (assets, fight_start))?;
                flash = next_flash;
                sounds = next_sounds;
                Ok(replies)
            },
        )?;
        if let Some(flash) = flash {
            super::super::flashback::publish_flash(&mut self.scene.colours, flash);
        }
        self.equipment(&report)?;
        Ok((report, sounds))
    }
}

impl Actors {
    fn scene_turn(
        &mut self,
        frame: &FrameAwaitingReply<'_>,
        input: (Set<ControllerButton>, ActorBeat),
        (content, fight_start): (&Content, FightStart),
    ) -> Result<SceneTurn, intro::Fault> {
        if fight_start == FightStart::AtThisCut
            && frame
                .requests()
                .any(|request| request == FlashbackRequest::StartZebesFight)
        {
            self.start(frame.state().height, actors_content(content)?)?;
        }
        if frame
            .discovery_requests()
            .any(|request| request == DiscoveryRequest::StartDiscovery)
        {
            self.start_discovery(actors_content(content)?)?;
        }
        if self.discovery.is_some() {
            let turn = self.discovery_turn(
                intro_discovery::Frame {
                    dissolve: frame.state().dissolve,
                    finish: frame
                        .discovery_requests()
                        .find(|request| *request == DiscoveryRequest::FinishDiscovery),
                    parity: input.1.parity,
                },
                input.1,
                actors_content(content)?,
            )?;
            return Ok((
                EncounterReplies {
                    discovery: turn.reply,
                    ..EncounterReplies::QUIET
                },
                None,
                turn.sounds,
            ));
        }
        if self.battle.is_none() {
            return Ok((EncounterReplies::QUIET, None, Vec::new()));
        }
        let turn = self.turn(frame, input, actors_content(content)?)?;
        Ok((
            EncounterReplies {
                fight: turn.reply,
                ..EncounterReplies::QUIET
            },
            turn.flash,
            turn.sounds,
        ))
    }
}

fn heard(answers: &impl Answers) -> Result<MusicReply, Fault> {
    answers
        .music()
        .ok_or(Fault::Intro(intro::Fault::UnobservedMusic))
}

pub(super) fn actors_content(content: &Content) -> Result<&ActorsContent, intro::Fault> {
    content.actors.as_ref().ok_or(intro::Fault::ZebesFightRoom)
}

impl PlayingIntro {
    fn interrupt_battle(
        &mut self,
        beat: impl FnOnce() -> super::intro_actor::ActorBeat,
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<Option<(IntroReport, Vec<Sound>)>, Fault> {
        let pressed = answers.pending_buttons();
        let music = heard(answers)?;
        match answers.intro_timing() {
            IntroTiming::FinalisingSprites => {
                let report = self
                    .finish((pressed, music), beat(), context)
                    .map_err(Fault::Intro)?;
                self.pending = Some(Pending::SpriteCommit);
                Ok(Some(report))
            }
            IntroTiming::ClearingText | IntroTiming::PreparingReturn => {
                self.pending = Some(Pending::BeforeRoom { pressed, music });
                Ok(None)
            }
            IntroTiming::SettingUpFight
            | IntroTiming::SettingUpDiscovery
            | IntroTiming::Unspecified => Err(Fault::Intro(intro::Fault::IntroTiming)),
        }
    }

    pub(super) fn step(
        mut self: Box<Self>,
        (work, count): (FrameEnd, u16),
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<Stepped, Fault> {
        let before = self.scene.intro.stage;
        let beat = || super::intro_actor::ActorBeat::new(count, answers);
        let finished = finished(work);
        let mut drawn = finished;
        let mut report = match work {
            FrameEnd::NoneFinished if self.pending.is_some() => None,
            FrameEnd::NoneFinished
                if self.actors.battle.is_some()
                    && answers.intro_timing() != IntroTiming::SettingUpDiscovery =>
            {
                drawn = 1;
                self.interrupt_battle(beat, context, answers)?
            }
            FrameEnd::NoneFinished if matches!(&self.actors.discovery, Some(discovery) if super::super::discovery::room_continues(discovery.encounter())) =>
            {
                self.pending = Some(Pending::BeforeRoom {
                    pressed: answers.pending_buttons(),
                    music: heard(answers)?,
                });
                drawn = 1;
                None
            }
            FrameEnd::NoneFinished => {
                self.interrupt(
                    (answers.pending_buttons(), heard(answers)?),
                    context,
                    answers.intro_timing(),
                )
                .map_err(Fault::Intro)?;
                drawn = u16::from(self.pending.is_some());
                None
            }
            FrameEnd::OneFinished(_) if self.pending == Some(Pending::SpriteCommit) => {
                self.pending = None;
                drawn = 0;
                None
            }
            FrameEnd::OneFinished(pressed) => {
                drawn = u16::from(self.pending.is_none());
                Some(
                    self.finish((pressed, heard(answers)?), beat(), context)
                        .map_err(Fault::Intro)?,
                )
            }
            FrameEnd::TwoFinished(_) => return Err(Fault::TwoFinished),
        };
        let end = scene_mode::intro_end(before, report.as_ref().map(|(report, _)| report));
        let discovery = self
            .actors
            .discovery
            .as_mut()
            .and_then(super::DiscoveryRoom::take_publication)
            .map(|mut publication| {
                publication.show_caret(report.as_mut().and_then(|(intro, _)| intro.caret.take()));
                publication
            });
        Ok(Stepped {
            screen: Screen::Intro(self),
            discovery,
            finished,
            drawn,
            sounds: sounds(report),
            end,
        })
    }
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
