use super::{
    AdvancePress, EncounterReplies, Fault, FightInput, IntroContent, IntroReport, Rules,
    ScriptContext, State, begin_frame, without_room,
};
use flow::modes::{
    IntroCompletion, IntroCutTiming, IntroOpeningReport, ModeEnd, MusicLoadTiming, OpeningCut,
    OpeningCutRefusal, OpeningMusicContext, OpeningMusicState, OpeningRecipient, OpeningSceneWork,
    OpeningWorkReport, OpeningWorkTiming, take_opening_cut,
};
use scenes::intro::state::{IntroStage, RoomTurnCheckpoint};
use scenes::intro::{CutPermissions, Offer, Publication, RoomTurnAwaited};
use scenes::menu;
use serde::{Deserialize, Serialize};
use sound::{DemoPlayback, MusicBank, MusicReply};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playback {
    pub scene: State,
    pub opening: OpeningMusicState,
    pending: Option<RoomTurnCheckpoint>,
}

#[derive(Clone, Copy, Debug)]
pub struct ScriptCut {
    pub turn: ScriptTurn,
    pub load: MusicLoadTiming,
}

#[derive(Clone, Copy, Debug)]
pub enum ScriptTurn {
    Interrupted(AdvancePress),
    Resume(EncounterReplies),
    Frame(menu::FrameEnd, FightInput),
}

impl Playback {
    #[must_use]
    pub const fn new(scene: State, opening: OpeningMusicState) -> Self {
        Self {
            scene,
            opening,
            pending: None,
        }
    }

    #[must_use]
    pub const fn interrupted(&self) -> bool {
        self.pending.is_some()
    }

    pub(in crate::production) fn validate(
        &self,
        bank: &MusicBank,
    ) -> Result<(), OpeningCutRefusal> {
        if self.interrupted()
            && (self.opening.pass() != flow::modes::OpeningMusicPass::Open
                || self.opening.music().set_loading().is_some())
        {
            return Err(OpeningCutRefusal::InvalidContinuation);
        }
        self.opening.validate(flow::modes::Mode::Intro, bank)
    }

    pub(in crate::production) fn advance(
        &mut self,
        (content, rules): (&IntroContent, Rules),
        bank: &MusicBank,
        cut: ScriptCut,
    ) -> Result<Option<IntroReport>, Fault> {
        const START: &[CutPermissions] = &[CutPermissions {
            new_work: Offer::Offered,
            ..CutPermissions::NONE
        }];
        let (frames, intro) = match (cut.turn, self.interrupted()) {
            (ScriptTurn::Frame(end, _), false) => (end, IntroCutTiming::Ordinary),
            (ScriptTurn::Interrupted(_), false) => (
                menu::FrameEnd::NoneFinished,
                IntroCutTiming::Exceptional(START),
            ),
            (ScriptTurn::Resume(_), true) => (
                menu::FrameEnd::OneFinished(types::Set::default()),
                IntroCutTiming::Ordinary,
            ),
            _ => return Err(Fault::IntroRoomTurn),
        };
        let timing = OpeningCut {
            recipient: OpeningRecipient::Intro(Publication::None),
            frames,
            intro,
            work: OpeningWorkTiming::AtFrameEnd,
            load: cut.load,
        };
        let bank = OpeningMusicContext {
            bank,
            demo: DemoPlayback::Inactive,
        };
        let mut output = None;
        let mut failure = None;
        let script = ScriptContext { content, rules };
        take_opening_cut(&mut self.opening, timing, bank, |work| {
            let music = intro_music(work)?;
            let frame = cut
                .turn
                .perform((&mut self.scene, &mut self.pending), script, music);
            failure = frame.as_ref().err().copied();
            let frame = frame.map_err(|_| OpeningCutRefusal::SceneCoverage)?;
            let report = cut.turn.report(self.scene.intro.stage, (music, &frame));
            output = Some(frame);
            Ok(OpeningWorkReport::Intro(report))
        })
        .map_err(|reason| failure.unwrap_or(Fault::Opening(reason)))?;
        Ok(output)
    }
}

const fn intro_music(work: &OpeningSceneWork) -> Result<&MusicReply, OpeningCutRefusal> {
    let OpeningSceneWork::Intro { music, .. } = work else {
        return Err(OpeningCutRefusal::WrongReport);
    };
    Ok(music)
}

impl ScriptTurn {
    fn report(
        self,
        stage: IntroStage,
        (music, frame): (&MusicReply, &IntroReport),
    ) -> IntroOpeningReport {
        let (completed, publication) = if matches!(self, Self::Interrupted(_)) {
            (IntroCompletion::Pending, Publication::None)
        } else {
            (IntroCompletion::Completed, Publication::Published)
        };
        IntroOpeningReport {
            completed,
            publication,
            end: if stage == IntroStage::Done {
                Some(ModeEnd::IntroFinished)
            } else {
                None
            },
            sample: if matches!(self, Self::Resume(_)) {
                None
            } else {
                Some(music.clone())
            },
            offers: frame.music.clone(),
        }
    }

    fn perform(
        self,
        (state, pending): (&mut State, &mut Option<RoomTurnCheckpoint>),
        script: ScriptContext<'_>,
        music: &MusicReply,
    ) -> Result<IntroReport, Fault> {
        let before = state.intro.stage;
        if before == IntroStage::Done {
            return Err(Fault::FlightBegins);
        }
        let report = match self {
            Self::Interrupted(pressed) => {
                let (report, turn) =
                    begin_frame(&mut state.intro, pressed, music, script).interrupt();
                *pending = Some(turn.checkpoint());
                report
            }
            Self::Resume(replies) => {
                let turn = RoomTurnAwaited::restore(pending.take().ok_or(Fault::IntroRoomTurn)?);
                turn.resume(&mut state.intro, script, replies)
            }
            Self::Frame(menu::FrameEnd::OneFinished(pressed), fight) => {
                let press = pressed.values().any(|&button| button).into();
                let room = begin_frame(&mut state.intro, press, music, script);
                let replies = match fight {
                    FightInput::Integrated => without_room(before, &room)?,
                    FightInput::Scoped(fight) => EncounterReplies {
                        fight,
                        ..EncounterReplies::QUIET
                    },
                    FightInput::ScopedScene(replies) => replies,
                };
                room.finish(replies)
            }
            Self::Frame(_, _) => return Err(Fault::IntroRoomTurn),
        };
        report.publish_colours(&mut state.colours, None);
        Ok(report)
    }
}
