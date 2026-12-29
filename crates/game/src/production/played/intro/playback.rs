use super::{AdvancePress, EncounterReplies, Fault, FightInput, State};
use flow::modes::{
    IntroCutTiming, IntroOpeningReport, Mode, MusicLoadTiming, OpeningCut, OpeningCutFailure,
    OpeningCutRefusal, OpeningMusicContext, OpeningMusicPass, OpeningMusicState, OpeningRecipient,
    OpeningSceneWork, OpeningWorkReport, OpeningWorkTiming, take_opening_cut,
};
use scenes::intro::state::{IntroRoom, IntroStage};
use scenes::intro::{
    CutPermissions, Installation, IntroContent, IntroCut, IntroCutEvent, IntroInstallation,
    IntroReport, IntroRoomContext, IntroRoomPlay, IntroRoomTurn, IntroRoomTurned, IntroTiming,
    IntroWork, Offer, Publication, RoomContributions, Rules, ScriptContext, take_cut,
};
use scenes::menu::FrameEnd;
use serde::{Deserialize, Serialize};
use sound::{DemoPlayback, MusicBank};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playback<Opening> {
    pub scene: State,
    pub opening: Opening,
    work: IntroWork<()>,
}

#[derive(Clone, Copy)]
pub(in crate::production) struct Script<'a> {
    pub content: &'a IntroContent,
    pub rules: Rules,
    pub bank: &'a MusicBank,
}

impl<'a> Script<'a> {
    const fn music(&self) -> OpeningMusicContext<'a> {
        OpeningMusicContext {
            bank: self.bank,
            demo: DemoPlayback::Inactive,
        }
    }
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
    Frame(FrameEnd, FightInput),
}

impl Playback<flow::modes::SavedOpeningMusic> {
    pub fn restore_music(
        self,
        bank: &MusicBank,
    ) -> Result<Playback<OpeningMusicState>, OpeningCutRefusal> {
        Ok(Playback {
            scene: self.scene,
            opening: self.opening.restore(bank)?,
            work: self.work,
        })
    }
}

impl Playback<OpeningMusicState> {
    #[must_use]
    pub const fn new(scene: State, opening: OpeningMusicState) -> Self {
        Self {
            scene,
            opening,
            work: IntroWork::AtRest,
        }
    }

    #[must_use]
    pub const fn is_interrupted(&self) -> bool {
        matches!(self.work, IntroWork::AwaitingRoom { .. })
    }

    pub(in crate::production) fn validate(
        &self,
        bank: &MusicBank,
    ) -> Result<(), OpeningCutRefusal> {
        self.opening.validate(Mode::Intro, bank)?;
        match (&self.work, self.opening.pass()) {
            (IntroWork::AtRest, OpeningMusicPass::AwaitingPass | OpeningMusicPass::Open) => Ok(()),
            (
                IntroWork::AwaitingRoom {
                    room,
                    frame,
                    sample,
                },
                OpeningMusicPass::Open,
            ) if Some(room) == self.scene.intro.stage.room().as_ref()
                && self.opening.music().set_loading().is_none()
                && sample.music == self.opening.music().reply()
                && frame.stage_step == IntroReport::empty() =>
            {
                Ok(())
            }
            _ => Err(OpeningCutRefusal::InvalidContinuation),
        }
    }

    pub(in crate::production) fn advance(
        &mut self,
        script: Script<'_>,
        cut: ScriptCut,
    ) -> Result<Option<IntroReport>, Fault> {
        before_flight(self.scene.intro.stage)?;
        let opening = cut.timing(&self.work)?;
        let music_context = script.music();
        let mut completed = None;
        let mut timing_state = IntroTiming {
            scene: self.scene.intro.clone(),
            room: self.scene.intro.stage.room(),
            work: std::mem::replace(&mut self.work, IntroWork::AtRest),
        };
        let _ = take_opening_cut(&mut self.opening, opening, music_context, |work| {
            let input = cut.turn.input(work).map_err(Fault::Opening)?;
            let events = take_cut(
                &mut timing_state,
                &input,
                ScriptContext {
                    content: script.content,
                    rules: script.rules,
                },
                &mut cut.turn.receiver(),
            );
            let report = IntroOpeningReport::from_events(&events, timing_state.publication());
            completed = Some(receipt(events, &mut timing_state.work)?);
            Ok(OpeningWorkReport::Intro(report))
        })
        .map_err(opening_fault)?;
        self.scene.show(timing_state.scene);
        self.work = timing_state.work;
        if let Some(report) = &completed {
            report.publish_colours(&mut self.scene.colours, None);
        }
        Ok(completed)
    }
}

const fn opening_fault(failure: OpeningCutFailure<Fault>) -> Fault {
    match failure {
        OpeningCutFailure::Scene(fault) => fault,
        OpeningCutFailure::Opening(reason) => Fault::Opening(reason),
    }
}

impl ScriptCut {
    fn timing(self, work: &IntroWork<()>) -> Result<OpeningCut<'static>, Fault> {
        const START: &[CutPermissions] = &[CutPermissions {
            new_work: Offer::Offered,
            ..CutPermissions::NONE
        }];
        let cut = OpeningCut {
            recipient: OpeningRecipient::Intro(Publication::None),
            frames: FrameEnd::NoneFinished,
            intro: IntroCutTiming::Ordinary,
            work: OpeningWorkTiming::AtFrameEnd,
            load: self.load,
        };
        match (self.turn, work) {
            (ScriptTurn::Frame(frames, _), IntroWork::AtRest) => Ok(OpeningCut { frames, ..cut }),
            (ScriptTurn::Interrupted(_), IntroWork::AtRest) => Ok(OpeningCut {
                intro: IntroCutTiming::Exceptional(START),
                ..cut
            }),
            (ScriptTurn::Resume(_), IntroWork::AwaitingRoom { .. }) => Ok(OpeningCut {
                frames: FrameEnd::OneFinished(types::Set::default()),
                ..cut
            }),
            _ => Err(Fault::IntroRoomTurn),
        }
    }
}

impl ScriptTurn {
    fn input(self, work: &OpeningSceneWork) -> Result<IntroCut, OpeningCutRefusal> {
        let OpeningSceneWork::Intro { permissions, music } = work else {
            return Err(OpeningCutRefusal::WrongReport);
        };
        Ok(IntroCut {
            permissions: *permissions,
            pressed: self.pressed(),
            music: music.clone(),
            frame_count: types::Parity::Even,
        })
    }

    fn pressed(self) -> AdvancePress {
        match self {
            Self::Interrupted(pressed) => pressed,
            Self::Frame(FrameEnd::OneFinished(pressed), _) => {
                crate::production::systems::intro_press(&pressed)
            }
            Self::Frame(_, _) | Self::Resume(_) => AdvancePress::None,
        }
    }

    const fn receiver(self) -> FightInput {
        match self {
            Self::Frame(_, input) => input,
            Self::Resume(replies) => FightInput::ScopedScene(replies),
            Self::Interrupted(_) => FightInput::Integrated,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FightTurnRefusal {
    OutOfScope,
}

impl IntroRoomPlay for FightInput {
    type Picture = ();
    type Refusal = FightTurnRefusal;

    fn install(&mut self, _: IntroInstallation) -> Installation {
        Installation::Accepted
    }

    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        _: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<()>, FightTurnRefusal> {
        let replies = match (*self, turn) {
            (Self::Scoped(fight), IntroRoomTurn::Fight { .. }) => Ok(EncounterReplies {
                fight,
                ..EncounterReplies::QUIET
            }),
            (Self::ScopedScene(replies), _) => Ok(replies),
            _ => Err(FightTurnRefusal::OutOfScope),
        }?;
        Ok(IntroRoomTurned {
            replies,
            sounds: Vec::new(),
            picture: RoomContributions {
                encounter: (),
                samus: (),
                shots: (),
            },
        })
    }
}

const fn before_flight(stage: IntroStage) -> Result<(), Fault> {
    if matches!(stage, IntroStage::Done) {
        Err(Fault::FlightBegins)
    } else {
        Ok(())
    }
}

fn receipt(events: Vec<IntroCutEvent<()>>, work: &mut IntroWork<()>) -> Result<IntroReport, Fault> {
    let terminal = events.into_iter().find_map(|event| match event {
        IntroCutEvent::Published(frame) => Some(Ok(frame.report)),
        IntroCutEvent::RoomRefused(room) => Some(Err(match room {
            IntroRoom::Fight => Fault::ZebesFightRoom,
            IntroRoom::Discovery => Fault::DiscoveryRoom,
        })),
        IntroCutEvent::Sampled { .. }
        | IntroCutEvent::DrawAsked
        | IntroCutEvent::Scene(_)
        | IntroCutEvent::Music(_)
        | IntroCutEvent::Installed(_)
        | IntroCutEvent::InstallationRefused(_)
        | IntroCutEvent::RoomTurned(_)
        | IntroCutEvent::RoomSound(_)
        | IntroCutEvent::WorkCompleted => None,
    });
    match terminal {
        Some(result) => result,
        None => match work {
            IntroWork::AwaitingRoom { frame, .. } => Ok(std::mem::replace(
                &mut frame.stage_step,
                IntroReport::empty(),
            )),
            IntroWork::AtRest
            | IntroWork::AwaitingSceneEnd { .. }
            | IntroWork::AwaitingPublication(_) => Err(Fault::IntroRoomTurn),
        },
    }
}
