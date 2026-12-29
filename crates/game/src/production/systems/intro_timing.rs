use crate::production::played::front_end::intro::actors_content;
use crate::production::played::front_end::{
    Actors, Answers, Content, DiscoveryRoom, Fault, IntroPicturePublication, PlayingIntro,
    Producing, ScreenOutput, Session, Sound, intro_actor::FightWork, intro_discovery,
};
use crate::production::played::intro::{self, EncounterReplies};
use flow::modes::IntroOpeningReport;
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SpriteColours {
    set: render::SpriteSet,
    colours: render::RowColours,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Picture {
    colours: Option<SpriteColours>,
    encounter: crate::intent::SpriteDraw,
    discovery: Option<crate::production::played::discovery::Publication>,
    weapons: [crate::intent::SpriteDraw; projectiles::INTRO_PRESENTATIONS],
}

#[derive(Default)]
struct FightDraws {
    encounter: crate::intent::SpriteDraw,
    weapons: [crate::intent::SpriteDraw; projectiles::INTRO_PRESENTATIONS],
}

impl PlayingIntro {
    pub(in crate::production) fn publication(&self) -> scenes::intro::Publication {
        let Some(work) = &self.pending else {
            return scenes::intro::Publication::None;
        };
        work.timing.publication()
    }

    pub(in crate::production) fn advance_timing(
        &mut self,
        permissions: CutPermissions,
        music: &MusicReply,
        turn: &mut Producing<'_, impl Answers>,
    ) -> Result<IntroOpeningReport, Fault> {
        let published_stage = self.scene.intro.stage;
        let count = turn
            .output
            .clock
            .ok_or(Fault::CheckpointContent)?
            .finished_frames;
        let parity = crate::production::played::frame::parity(count);
        let mut work =
            self.pressed_work(turn.end.work, permissions, turn.answers.pending_buttons());
        let cut = IntroCut {
            permissions,
            pressed: super::intro_press(&work.pressed),
            music: music.clone(),
            frame_count: parity,
        };
        let events = self.take_cut(&mut work, &cut, &turn.context)?;
        let discovery_installed = events.contains(&IntroCutEvent::Installed(
            scenes::intro::state::IntroRoom::Discovery,
        ));
        let report = IntroOpeningReport::from_events(&events, work.timing.publication());
        let mut published = turn
            .output
            .receive_intro_events(self, events, published_stage)?;
        if discovery_installed && matches!(work.timing.work, IntroWork::AwaitingRoom { .. }) {
            self.scene.show(work.timing.scene.clone());
        }
        if !matches!(work.timing.work, IntroWork::AtRest) {
            self.pending = Some(work);
        }
        turn.output
            .publish_intro(self, &mut published, turn.context.content)?;
        Ok(report)
    }

    fn pressed_work(
        &mut self,
        completed: FrameEnd,
        permissions: CutPermissions,
        pending: Set<ControllerButton>,
    ) -> Box<TimedWork> {
        let TimedWork {
            timing,
            pressed: held,
        } = *self.timed_work();
        let pressed =
            if matches!(timing.work, IntroWork::AtRest) && permissions.new_work.is_offered() {
                match completed {
                    FrameEnd::OneFinished(finished) => finished,
                    FrameEnd::NoneFinished | FrameEnd::TwoFinished(_) => pending,
                }
            } else {
                held
            };
        Box::new(TimedWork { timing, pressed })
    }

    fn timed_work(&mut self) -> Box<TimedWork> {
        match self.pending.take() {
            Some(pending) => pending,
            None => Box::new(TimedWork {
                timing: IntroTiming {
                    scene: self.scene.intro.clone(),
                    room: self.installed_room(),
                    work: IntroWork::AtRest,
                },
                pressed: Set::default(),
            }),
        }
    }

    fn take_cut(
        &mut self,
        work: &mut TimedWork,
        cut: &IntroCut,
        context: &Session<'_>,
    ) -> Result<Vec<IntroCutEvent<Picture>>, Fault> {
        let mut recipient = Receiver {
            actors: &mut self.actors,
            assets: context.content,
            parity: cut.frame_count,
            pressed: work.pressed,
            fault: None,
        };
        let events = scenes::intro::take_cut(
            &mut work.timing,
            cut,
            ScriptContext {
                content: &context.content.intro,
                rules: context.rules.intro,
            },
            &mut recipient,
        );
        intro_fault(recipient.fault)?;
        Ok(events)
    }

    fn discovery_picture(
        &mut self,
        published_stage: scenes::intro::state::IntroStage,
        report: Option<&mut IntroReport>,
        content: &Content,
    ) -> Result<Option<crate::production::played::discovery::Publication>, intro::Fault> {
        use crate::production::played::discovery;
        let Some(room) = &mut self.actors.discovery else {
            return Ok(None);
        };
        if let Some(mut publication) = room.take_publication() {
            publication.show_caret(report.and_then(|intro| intro.caret.take()));
            return Ok(Some(publication));
        }
        let Some(observed) = report else {
            return Ok(None);
        };
        let Some(_) =
            scenes::intro::discovery_picture_clear(published_stage, &self.scene.intro, observed)
        else {
            return Ok(None);
        };
        let art = actors_content(content)?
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
            intro_discovery::refused_room_turn,
        )?;
        publication.show_caret(observed.caret.take());
        Ok(Some(publication))
    }

    fn installed_room(&self) -> Option<scenes::intro::state::IntroRoom> {
        use scenes::intro::state::IntroRoom;
        match self.actors.battle {
            Some(_) => Some(IntroRoom::Fight),
            None => self.actors.discovery.as_ref().map(|_| IntroRoom::Discovery),
        }
    }

    fn receive_event(
        &mut self,
        event: IntroCutEvent<Picture>,
        output: &mut ScreenOutput,
        published: &mut Option<IntroReport>,
    ) -> Result<(), Fault> {
        let sounds = &mut output.sounds;
        match event {
            IntroCutEvent::DrawAsked => {
                output.intro_draw();
                Ok(())
            }
            IntroCutEvent::Music(music) => {
                sounds.push(Sound::Music(music));
                Ok(())
            }
            IntroCutEvent::Scene(IntroEvent::EquipmentSet(equipment)) => {
                self.actors.equip(equipment).map_err(Fault::Intro)
            }
            IntroCutEvent::Scene(IntroEvent::Effect(offer)) | IntroCutEvent::RoomSound(offer) => {
                sounds.push(Sound::Effect(offer));
                Ok(())
            }
            IntroCutEvent::Published(frame) => {
                self.scene.show(frame.scene);
                frame.report.publish_colours(&mut self.scene.colours, None);
                self.publish_room(frame.room);
                *published = Some(frame.report);
                Ok(())
            }
            IntroCutEvent::InstallationRefused(_) | IntroCutEvent::RoomRefused(_) => {
                Err(Fault::Intro(intro::Fault::IntroRoomTurn))
            }
            IntroCutEvent::WorkCompleted
            | IntroCutEvent::Sampled { .. }
            | IntroCutEvent::Installed(_)
            | IntroCutEvent::Scene(_)
            | IntroCutEvent::RoomTurned(_) => Ok(()),
        }
    }

    fn publish_room(&mut self, room: Option<scenes::intro::RoomPicture<Picture>>) {
        if let Some(current) = room {
            self.publish_picture(current);
        }
    }

    fn publish_picture(&mut self, current: scenes::intro::RoomPicture<Picture>) {
        if let Some(SpriteColours { set, colours }) = current.encounter.colours {
            self.scene.colours.replace_sprite_row(set, colours);
        }
        if let Some(SpriteColours { set, colours }) =
            current.samus.and_then(|picture| picture.colours)
        {
            self.scene.colours.lay_sprite_set(set, &colours.seen());
        }
        if let Some(discovery) = &mut self.actors.discovery {
            discovery.retain_publication(current.encounter.discovery);
        }
        if let Some(battle) = &mut self.actors.battle {
            battle.drawn(
                current
                    .shots
                    .map(|picture| picture.weapons)
                    .unwrap_or_default(),
                current.encounter.encounter,
            );
        }
    }
}

struct IntroPublication {
    previous: scenes::intro::state::IntroStage,
    report: Option<IntroReport>,
}

impl ScreenOutput {
    fn receive_intro_events(
        &mut self,
        intro: &mut PlayingIntro,
        events: Vec<IntroCutEvent<Picture>>,
        previous: scenes::intro::state::IntroStage,
    ) -> Result<IntroPublication, Fault> {
        self.draws = 0;
        let mut published = None;
        for event in events {
            intro.receive_event(event, self, &mut published)?;
        }
        Ok(IntroPublication {
            previous,
            report: published,
        })
    }

    fn publish_intro(
        &mut self,
        intro: &mut PlayingIntro,
        publication: &mut IntroPublication,
        content: &Content,
    ) -> Result<(), Fault> {
        self.intro_picture = publication.report.as_ref().map(|_| IntroPicturePublication);
        self.discovery = intro
            .discovery_picture(publication.previous, publication.report.as_mut(), content)
            .map_err(Fault::Intro)?;
        Ok(())
    }

    const fn intro_draw(&mut self) {
        self.draws = self.draws.saturating_add(1);
    }
}

struct Receiver<'a> {
    actors: &'a mut Actors,
    assets: &'a Content,
    parity: types::Parity,
    pressed: Set<ControllerButton>,
    fault: Option<intro::Fault>,
}

pub(in crate::production) fn motion(
    content: &super::front_end::ActorsContent,
    items: types::Set<types::Item>,
) -> Result<super::intro_rooms::Motion<'_>, intro::Fault> {
    use player::appearance::{GrappleActivity, PulseObservations, Reading};
    if items.contains(types::Item::SpeedBooster) || items.contains(types::Item::GrappleBeam) {
        Err(intro::Fault::UnsupportedEquipment)
    } else {
        Ok(super::intro_rooms::Motion {
            movement: &content.room.movement,
            appearance: &content.room.appearance,
            movement_rules: &content.rules.movement,
            appearance_rules: &content.rules.appearance,
            items,
            sounds_waiting: sound::SoundsWaiting::NONE,
            charge: player::appearance::Charge::new(0).ok_or(intro::Fault::IntroControls)?,
            hurt: PulseObservations {
                suit: Reading::Unreadable,
                grapple: Reading::Read(GrappleActivity::Dormant),
            },
        })
    }
}

impl Receiver<'_> {
    fn fight(
        &mut self,
        participation: scenes::intro::SamusTurn,
        encounter: types::Parity,
        turn: &scenes::intro::IntroRoomContext<'_>,
    ) -> Result<scenes::intro::IntroRoomTurned<Picture>, intro::Fault> {
        let returning = scenes::intro::return_dissolve(&flashback_requests(turn.report));
        let presentation = self.actors.battle.as_ref().map(|battle| FightDraws {
            encounter: battle.encounter_draw.clone(),
            weapons: battle.weapon_draws.clone(),
        });
        let fight = self.actors.fight_turn(
            FightWork {
                participation,
                dissolve: turn.scene.dissolve,
                returning,
                encounter_parity: encounter,
                movie_pressed: self.pressed,
                actor_parity: self.parity,
            },
            actors_content(self.assets)?,
        )?;
        let encounter_colours = fight.flash.map(flash_colours).transpose()?;
        let samus_colours = fight.suit.map(suit_colours).transpose()?;
        let draws = match (&mut self.actors.battle, presentation) {
            (Some(battle), Some(before)) => FightDraws {
                encounter: std::mem::replace(&mut battle.encounter_draw, before.encounter),
                weapons: std::mem::replace(&mut battle.weapon_draws, before.weapons),
            },
            _ => FightDraws::default(),
        };
        Ok(fight_turned(fight, encounter_colours, samus_colours, draws))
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
                parity: self.parity,
            },
            actors_content(self.assets)?,
        )?;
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
            sounds: discovery.sounds,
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

fn fight_turned(
    fight: crate::production::played::front_end::intro_actor::FightTurn,
    encounter_colours: Option<SpriteColours>,
    samus_colours: Option<SpriteColours>,
    FightDraws {
        encounter: encounter_draw,
        weapons: weapon_draws,
    }: FightDraws,
) -> scenes::intro::IntroRoomTurned<Picture> {
    scenes::intro::IntroRoomTurned {
        replies: EncounterReplies {
            fight: fight.reply,
            ..EncounterReplies::QUIET
        },
        sounds: fight.sounds,
        picture: scenes::intro::RoomContributions {
            encounter: Picture {
                encounter: encounter_draw,
                colours: encounter_colours,
                ..Picture::default()
            },
            samus: Picture {
                colours: samus_colours,
                ..Picture::default()
            },
            shots: Picture {
                weapons: weapon_draws,
                ..Picture::default()
            },
        },
    }
}

fn flashback_requests(report: &scenes::intro::IntroReport) -> Vec<scenes::intro::FlashbackRequest> {
    report
        .events
        .iter()
        .copied()
        .filter_map(flashback_request)
        .collect()
}

const fn flashback_request(event: IntroEvent) -> Option<scenes::intro::FlashbackRequest> {
    match event {
        IntroEvent::Flashback(request) => Some(request),
        IntroEvent::TextCleared
        | IntroEvent::Effect(_)
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::Discovery(_)
        | IntroEvent::PictureSelected(_)
        | IntroEvent::FlashingLightsBegin
        | IntroEvent::Layout(_)
        | IntroEvent::TextUpdates(_) => None,
    }
}

fn flash_colours(flash: scenes::flashback::FlashRow) -> Result<SpriteColours, intro::Fault> {
    let scenes::flashback::ImagePalette(sprite) = flash.sprite;
    let set = render::SpriteSet::new(sprite).ok_or(intro::Fault::IntroRoomTurn)?;
    Ok(SpriteColours {
        set,
        colours: flash.row_colours(),
    })
}

fn suit_colours(tint: render::RowColours) -> Result<SpriteColours, intro::Fault> {
    let set = render::SpriteSet::new(data::assets::actors::SpriteRow::SUIT.get())
        .ok_or(intro::Fault::IntroRoomTurn)?;
    Ok(SpriteColours { set, colours: tint })
}

const fn intro_fault(found: Option<intro::Fault>) -> Result<(), Fault> {
    match found {
        Some(fault) => Err(Fault::Intro(fault)),
        None => Ok(()),
    }
}
