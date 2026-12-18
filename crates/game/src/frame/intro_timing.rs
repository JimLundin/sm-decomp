use crate::production::played::front_end::intro::{
    Pending, actors_content, heard, intro_script, sounds,
};
use crate::production::played::front_end::{
    Actors, Answers, Content, DiscoveryRoom, Fault, IntroPicturePublication, PlayingIntro, Screen,
    Session, Sound, Stepped, finished,
    intro_actor::{ActorBeat, FightWork},
    intro_discovery,
};
use crate::production::played::intro::{self, EncounterReplies};
use crate::production::scene_mode;
use flow::modes::{FirstIntroWork, IntroAdmission, Mode, admit_intro_cut};
use scenes::cut::CutEnd;
use scenes::intro::{
    CutPermissions, IntroCut, IntroCutEvent, IntroTiming, IntroWork, ScriptContext,
};
use scenes::intro::{DiscoveryRequest, IntroEvent, IntroReport};
use scenes::menu::FrameEnd;
use sound::MusicReply;
use types::{ControllerButton, Set};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(in crate::production) struct TimedWork {
    timing: IntroTiming<Picture>,
    pressed: Set<ControllerButton>,
    music: MusicReply,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Picture {
    colours: Option<render::Palette>,
    encounter: crate::intent::SpriteDraw,
    discovery: Option<crate::production::played::discovery::Publication>,
    weapons: crate::production::played::intro_missiles::WeaponDraws,
}

fn admit(work: FrameEnd, answers: &impl Answers) -> Result<CutPermissions, Fault> {
    let completion = match work {
        FrameEnd::NoneFinished => CutEnd::Unfinished,
        FrameEnd::OneFinished(_) => CutEnd::Finished,
        FrameEnd::TwoFinished(_) => return Err(Fault::TwoFinished),
    };
    let admitted = admit_intro_cut(
        Mode::Intro,
        FirstIntroWork::Eligible,
        answers.intro_timing(),
        completion,
    )
    .map_err(Fault::IntroCoverage)?;
    match admitted.admission {
        IntroAdmission::Admitted(permissions) => Ok(permissions),
        IntroAdmission::Withheld => Ok(CutPermissions::NONE),
    }
}

pub(in crate::production) fn step(
    state: Box<PlayingIntro>,
    input: (FrameEnd, u16),
    context: &Session<'_>,
    answers: &impl Answers,
) -> Result<Stepped, Fault> {
    state.advance_timing(input, context, answers)
}

impl PlayingIntro {
    fn advance_timing(
        mut self: Box<Self>,
        (work, count): (FrameEnd, u16),
        context: &Session<'_>,
        answers: &impl Answers,
    ) -> Result<Stepped, Fault> {
        let permissions = admit(work, answers)?;
        let published_stage = self.scene.intro.stage;
        let beat = ActorBeat::new(count, answers);
        let (report, drawn, directly_offered) = match self.pending.take() {
            Some(Pending::Timed(timed)) => {
                self.timed(*timed, (work, beat, permissions), (context, answers))?
            }
            Some(legacy) => {
                self.pending = Some(legacy);
                self.legacy((work, beat), permissions, (context, answers))?
            }
            None if permissions.new_work.offered() => {
                let timed = TimedWork {
                    timing: IntroTiming {
                        scene: self.scene.intro.clone(),
                        room: self.installed_room(),
                        work: IntroWork::AtRest,
                    },
                    pressed: Set::default(),
                    music: heard(answers)?,
                };
                self.timed(timed, (work, beat, permissions), (context, answers))?
            }
            None => (None, 0, Vec::new()),
        };
        let intro_picture = report.is_some();
        let end = scene_mode::intro_end(published_stage, report.as_ref().map(|(report, _)| report));
        let mut report = report;
        let discovery = self
            .discovery_picture(
                published_stage,
                report.as_mut().map(|(intro, _)| intro),
                context,
            )
            .map_err(Fault::Intro)?;
        let mut offered = directly_offered;
        offered.extend(sounds(report));
        Ok(Stepped {
            intro_picture: if intro_picture {
                Some(IntroPicturePublication)
            } else {
                None
            },
            screen: Screen::Intro(self),
            discovery,
            finished: finished(work),
            drawn,
            sounds: offered,
            end,
        })
    }

    fn discovery_picture(
        &mut self,
        published_stage: scenes::intro::state::IntroStage,
        report: Option<&mut IntroReport>,
        context: &Session<'_>,
    ) -> Result<Option<crate::production::played::discovery::Publication>, intro::Fault> {
        use crate::production::played::discovery;
        let Some(room) = &mut self.actors.discovery else {
            return Ok(None);
        };
        if let Some(mut publication) = room.take_publication() {
            publication.show_caret(report.and_then(|intro| intro.caret.take()));
            return Ok(Some(publication));
        }
        let Some(report) = report else {
            return Ok(None);
        };
        if scenes::intro::discovery_picture_clear(published_stage, &self.scene.intro, report)
            .is_none()
        {
            return Ok(None);
        }
        let art = actors_content(context.content)?
            .discovery
            .as_ref()
            .ok_or(intro::Fault::DiscoveryRoom)?;
        let mut hidden = room.encounter().clone();
        let mut publication = art.turn(
            &mut hidden,
            discovery::Cut {
                end: discovery::CutEnd::Finished,
                request: None,
            },
            || Err(intro::Fault::IntroRoomTurn),
        )?;
        publication.show_caret(report.caret.take());
        Ok(Some(publication))
    }

    fn legacy(
        &mut self,
        (work, beat): (FrameEnd, ActorBeat),
        permissions: CutPermissions,
        (context, answers): (&Session<'_>, &impl Answers),
    ) -> Result<PreparedOutput, Fault> {
        if !permissions.publication.offered() {
            return Ok((None, 0, Vec::new()));
        }
        if self.pending == Some(Pending::SpriteCommit) {
            self.pending = None;
            return Ok((None, 0, Vec::new()));
        }
        let pressed = match work {
            FrameEnd::OneFinished(pressed) => pressed,
            FrameEnd::NoneFinished | FrameEnd::TwoFinished(_) => answers.pending_buttons(),
        };
        let report = self
            .finish((pressed, heard(answers)?), beat, context)
            .map_err(Fault::Intro)?;
        Ok((Some(report), 0, Vec::new()))
    }

    fn timed(
        &mut self,
        mut work: TimedWork,
        (completed, beat, permissions): (FrameEnd, ActorBeat, CutPermissions),
        (context, answers): (&Session<'_>, &impl Answers),
    ) -> Result<PreparedOutput, Fault> {
        let starting =
            matches!(work.timing.work, IntroWork::AtRest) && permissions.new_work.offered();
        if starting {
            work.pressed = match completed {
                FrameEnd::OneFinished(pressed) => pressed,
                FrameEnd::NoneFinished | FrameEnd::TwoFinished(_) => answers.pending_buttons(),
            };
        }
        let cut = IntroCut {
            permissions,
            pressed: work.pressed.values().any(|&down| down).into(),
            music: work.music.clone(),
            frame_count: beat.parity,
        };
        let script = intro_script(context);
        let mut recipient = Receiver {
            actors: &mut self.actors,
            assets: context.content,
            beat,
            pressed: work.pressed,
            fault: None,
            sounds: Vec::new(),
            colours: &self.scene.colours,
        };
        let events = scenes::intro::take_cut(
            &mut work.timing,
            &cut,
            ScriptContext {
                content: script.content,
                rules: script.rules,
            },
            &mut recipient,
        );
        if let Some(fault) = recipient.fault {
            return Err(Fault::Intro(fault));
        }
        let room_sounds = std::mem::take(&mut recipient.sounds);
        let discovery_installed = events.contains(&IntroCutEvent::Installed(
            scenes::intro::state::IntroRoom::Discovery,
        ));
        let mut output = self.receive(events, room_sounds)?;
        if discovery_installed && matches!(work.timing.work, IntroWork::AwaitingRoom { .. }) {
            self.scene.intro = work.timing.scene.clone();
        }
        if !matches!(work.timing.work, IntroWork::AtRest) {
            self.pending = Some(Pending::Timed(Box::new(work)));
        }
        output.1 = u16::from(starting);
        Ok(output)
    }

    fn receive(
        &mut self,
        events: Vec<IntroCutEvent<Picture>>,
        mut room_sounds: Vec<Sound>,
    ) -> Result<PreparedOutput, Fault> {
        let mut output = (None, 0, Vec::new());
        for event in events {
            self.receive_event(event, &mut room_sounds, &mut output)?;
        }
        Ok(output)
    }

    fn installed_room(&self) -> Option<scenes::intro::state::IntroRoom> {
        use scenes::intro::state::IntroRoom;
        if self.actors.battle.is_some() {
            return Some(IntroRoom::Fight);
        }
        self.actors.discovery.as_ref().map(|_| IntroRoom::Discovery)
    }

    fn receive_event(
        &mut self,
        event: IntroCutEvent<Picture>,
        room_sounds: &mut Vec<Sound>,
        output: &mut PreparedOutput,
    ) -> Result<(), Fault> {
        match event {
            IntroCutEvent::Music(music) => output.2.push(Sound::Music(music)),
            IntroCutEvent::Scene(IntroEvent::EquipmentSet(equipment)) => {
                self.actors.equip(equipment).map_err(Fault::Intro)?;
            }
            IntroCutEvent::Scene(IntroEvent::Click) => output.2.push(Sound::IntroClick),
            IntroCutEvent::RoomTurned(_) => output.2.append(room_sounds),
            IntroCutEvent::Published(frame) => {
                self.scene.intro = frame.scene;
                frame.report.publish_colours(&mut self.scene.colours, None);
                self.publish_room(frame.room);
                let mut publication = frame.report;
                publication
                    .events
                    .retain(|event| *event != IntroEvent::Click);
                publication.music.clear();
                output.0 = Some((publication, Vec::new()));
            }
            IntroCutEvent::InstallationRefused(_) | IntroCutEvent::RoomRefused(_) => {
                return Err(Fault::Intro(intro::Fault::IntroRoomTurn));
            }
            IntroCutEvent::Sampled { .. }
            | IntroCutEvent::DrawAsked
            | IntroCutEvent::Installed(_)
            | IntroCutEvent::Scene(_)
            | IntroCutEvent::RoomSound(_) => {}
        }
        Ok(())
    }

    fn publish_room(&mut self, room: Option<scenes::intro::RoomPicture<Picture>>) {
        let Some(room) = room else {
            return;
        };
        if let Some(colours) = room.encounter.colours {
            self.scene.colours = colours;
        }
        if let Some(discovery) = &mut self.actors.discovery {
            discovery.retain_publication(room.encounter.discovery);
        }
        if let Some(battle) = &mut self.actors.battle {
            battle.weapon_draws = room
                .shots
                .map(|picture| picture.weapons)
                .unwrap_or_default();
            battle.encounter_draw = room.encounter.encounter;
        }
    }
}

type PreparedOutput = (Option<(IntroReport, Vec<Sound>)>, u16, Vec<Sound>);

struct Receiver<'a> {
    actors: &'a mut Actors,
    assets: &'a Content,
    beat: ActorBeat,
    pressed: Set<ControllerButton>,
    fault: Option<intro::Fault>,
    sounds: Vec<Sound>,
    colours: &'a render::Palette,
}

impl Receiver<'_> {
    fn fight(
        &mut self,
        participation: scenes::intro::SamusTurn,
        encounter: types::Parity,
        turn: &scenes::intro::IntroRoomContext<'_>,
    ) -> Result<scenes::intro::IntroRoomTurned<Picture>, intro::Fault> {
        let returning = scenes::intro::return_dissolve(turn.report.events.iter().filter_map(
            |event| match event {
                IntroEvent::Flashback(request) => Some(*request),
                IntroEvent::TextCleared
                | IntroEvent::Click
                | IntroEvent::EquipmentSet(_)
                | IntroEvent::Discovery(_)
                | IntroEvent::PictureSelected(_)
                | IntroEvent::FlashingLightsBegin
                | IntroEvent::Layout(_)
                | IntroEvent::TextUpdates(_) => None,
            },
        ));
        let mut presentation = self
            .actors
            .battle
            .as_ref()
            .map(|battle| (battle.encounter_draw.clone(), battle.weapon_draws.clone()));
        let fight = self.actors.fight_turn(
            FightWork {
                participation,
                dissolve: turn.scene.dissolve,
                returning,
                parity: encounter,
            },
            (self.pressed, self.beat),
            actors_content(self.assets)?,
        )?;
        self.sounds = fight.sounds;
        let mut encounter_picture = Picture::default();
        if let Some(flash) = fight.flash {
            let mut colours = self.colours.clone();
            turn.report.publish_colours(&mut colours, Some(flash));
            encounter_picture.colours = Some(colours);
        }
        let mut shots = Picture::default();
        if let (Some(battle), Some((encounter_before, weapons_before))) =
            (&mut self.actors.battle, presentation.take())
        {
            encounter_picture.encounter =
                std::mem::replace(&mut battle.encounter_draw, encounter_before);
            shots.weapons = std::mem::replace(&mut battle.weapon_draws, weapons_before);
        }
        Ok(scenes::intro::IntroRoomTurned {
            replies: EncounterReplies {
                fight: fight.reply,
                ..EncounterReplies::QUIET
            },
            sounds: Vec::new(),
            picture: scenes::intro::RoomContributions {
                encounter: encounter_picture,
                samus: Picture::default(),
                shots,
            },
        })
    }

    fn discovery(
        &mut self,
        turn: &scenes::intro::IntroRoomContext<'_>,
    ) -> Result<scenes::intro::IntroRoomTurned<Picture>, intro::Fault> {
        let finish_request = IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery);
        let finish = if turn.report.events.contains(&finish_request) {
            Some(DiscoveryRequest::FinishDiscovery)
        } else {
            None
        };
        let discovery = self.actors.discovery_turn(
            intro_discovery::Frame {
                dissolve: turn.scene.dissolve,
                finish,
                parity: self.beat.parity,
            },
            self.beat,
            actors_content(self.assets)?,
        )?;
        self.sounds = discovery.sounds;
        let publication = self
            .actors
            .discovery
            .as_mut()
            .and_then(DiscoveryRoom::take_publication);
        Ok(scenes::intro::IntroRoomTurned {
            replies: EncounterReplies {
                discovery: discovery.reply,
                ..EncounterReplies::QUIET
            },
            sounds: Vec::new(),
            picture: scenes::intro::RoomContributions {
                encounter: Picture {
                    discovery: publication,
                    ..Picture::default()
                },
                samus: Picture::default(),
                shots: Picture::default(),
            },
        })
    }
}

impl scenes::intro::IntroRoomPlay for Receiver<'_> {
    type Picture = Picture;
    type Refusal = intro::Fault;

    fn install(
        &mut self,
        request: scenes::intro::IntroInstallation,
    ) -> scenes::intro::Installation {
        use scenes::intro::{Installation, IntroInstallation};
        let result = actors_content(self.assets).and_then(|content| match request {
            IntroInstallation::Fight { height } => self.actors.start(height, content),
            IntroInstallation::Discovery => self.actors.start_discovery(content),
        });
        match result {
            Ok(()) => Installation::Accepted,
            Err(fault) => {
                self.fault = Some(fault);
                Installation::Refused
            }
        }
    }

    fn turn(
        &mut self,
        work: scenes::intro::IntroRoomTurn,
        context: scenes::intro::IntroRoomContext<'_>,
    ) -> Result<scenes::intro::IntroRoomTurned<Picture>, Self::Refusal> {
        let result = match work {
            scenes::intro::IntroRoomTurn::Fight { samus, encounter } => {
                self.fight(samus, encounter, &context)
            }
            scenes::intro::IntroRoomTurn::Discovery => self.discovery(&context),
        };
        if let Err(fault) = result {
            self.fault = Some(fault);
        }
        result
    }
}
