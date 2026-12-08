use super::actor_picture::{ActorPictures, participation, room_point};
use crate::exact::shaft_picture::{ShaftDraw, ShaftSprite, dust_draw};
use crate::production::blackout::StandingFrame;
use crate::production::connected::inputs::Inputs;
use crate::production::played::{
    Content, Fault, State,
    ridley_picture::Spans,
    samus_picture::{self, BodyDraws},
    station::Enemies,
};
use actors::ceres::VentTurn;
use actors::ceres::picture::{
    BodyChoice, DrawView, ElevatorAtStart, PreScrollView, ShaftContribution, ShaftPicture,
    ShaftPictureOpportunity, ShaftPictureOrder, ShaftPreparation, ShaftRoute,
};
use hud::CountdownPicture;
use types::{Pair, Parts, Position};

struct PictureFrame<'a> {
    view: Position,
    shake: effects::quake::Offset,
    refresh: bool,
    timer: CountdownPicture,
    body: Option<BodyDraws>,
    held_body: Option<BodyDraws>,
    samus_turn: Option<&'a mut player::PlayerReport>,
}

impl State {
    fn shaft_picture_opportunity(
        &self,
        route: ShaftRoute,
        enemies: &Enemies,
    ) -> ShaftPictureOpportunity {
        let elevator = if self.elevator_locked() {
            ElevatorAtStart::Locked
        } else {
            ElevatorAtStart::Unlocked
        };
        ShaftPictureOpportunity::for_turn(route, enemies.shaft_actors.is_some(), elevator)
    }

    pub(in crate::production::played) fn play_body_picture(
        &self,
        her: &player::PlayerReport,
        health: player::health::PlayedFrame,
        view: Position,
        enemies: &Enemies,
        (inputs, new_room_work): (&Inputs, bool),
        content: &Content,
    ) -> Result<(Option<BodyDraws>, ShaftPictureOpportunity), Fault> {
        let opportunity =
            self.shaft_picture_opportunity(ShaftRoute::Play { new_room_work }, enemies);
        let when = new_room_work.then(|| samus_picture::draw_facts(inputs));
        let body = self.ordinary_fight_body(her, health, view, when, opportunity, content)?;
        Ok((body, opportunity))
    }

    pub(in crate::production::played) fn assemble_play_picture(
        &mut self,
        enemies: &mut Enemies,
        hud: (&hud::HudState, &hud::FrameOutputs),
        body: (Position, Option<BodyDraws>),
        (opportunity, samus_turn): (ShaftPictureOpportunity, &mut player::PlayerReport),
        quake: (effects::quake::Offset, bool),
        content: &Content,
    ) -> Result<Spans, Fault> {
        let (view, body) = body;
        let (shake, refresh) = quake;
        let ordinary = if enemies.shaft.is_some() {
            self.prepare_shaft_picture(
                opportunity,
                enemies,
                PictureFrame {
                    view,
                    shake,
                    refresh,
                    timer: hud.1.countdown.picture,
                    body,
                    held_body: None,
                    samus_turn: Some(samus_turn),
                },
                content,
            )?;
            Spans {
                samus: None,
                door: None,
            }
        } else {
            self.write_ordinary_sprites(body.as_ref(), enemies, view, content)?
        };
        self.room_video.prepare_play_hud(hud.0)?;
        Ok(ordinary)
    }

    pub(in crate::production::played) fn prepare_passage_shaft_picture(
        &mut self,
        enemies: &mut Enemies,
        view: Position,
        samus: player::movement::Samus,
        inputs: &Inputs,
        content: &Content,
    ) -> Result<(), Fault> {
        let opportunity = self.shaft_picture_opportunity(ShaftRoute::Passage, enemies);
        let ShaftPictureOpportunity::Prepare(_) = opportunity else {
            return Ok(());
        };
        let (body, held_body) =
            self.passage_shaft_body(samus, view, samus_picture::draw_facts(inputs), content)?;
        self.prepare_shaft_picture(
            opportunity,
            enemies,
            PictureFrame {
                view,
                shake: effects::quake::drawn_offset(enemies.quake, effects::quake::Time::Running),
                refresh: false,
                timer: CountdownPicture::Absent,
                body,
                held_body,
                samus_turn: None,
            },
            content,
        )
    }

    fn prepare_shaft_picture(
        &mut self,
        opportunity: ShaftPictureOpportunity,
        enemies: &mut Enemies,
        frame: PictureFrame<'_>,
        content: &Content,
    ) -> Result<(), Fault> {
        let ShaftPictureOpportunity::Prepare(preparation) = opportunity else {
            return Ok(());
        };
        let shaft = enemies.shaft.as_mut().ok_or(Fault::Escape)?;
        let turn = enemies.shaft_actors.ok_or(Fault::Escape)?;
        let art = &content.graphics.as_deref().ok_or(Fault::Escape)?.shaft;
        let effects = content.shaft_burst_art.as_ref().ok_or(Fault::Escape)?;
        let view = Pair {
            x: frame.view.x.pixel(),
            y: frame.view.y.pixel(),
        };
        let vent_turns = enemies
            .frame
            .iter()
            .flat_map(|frame| &frame.turns)
            .filter_map(|turn| {
                let Some(VentTurn::Mounted(result)) = turn.vent else {
                    return None;
                };
                Some((turn.at, participation(result)))
            });
        let actors = ActorPictures::resolve(
            &mut shaft.actor_clocks,
            turn,
            art.overlay_radius,
            shaft.vents.iter().copied().zip(vent_turns),
            (
                PreScrollView(room_point(self.vent_camera())),
                DrawView(room_point(view)),
            ),
            frame.refresh,
        );
        let stationary = shaft.effect_pictures(effects, view, frame.shake)?;
        let dust = preparation
            .dust_visit()
            .then(|| super::dust::advance(frame.samus_turn, view, content))
            .transpose()?
            .unwrap_or(super::dust::Placement::None);
        let mut draws = self.shaft_body_draws(preparation, frame.view, frame.body, frame.held_body);
        if let CountdownPicture::Shown { .. } = frame.timer {
            draws.push(sprite(
                ShaftPictureOrder::Countdown,
                ShaftSprite::Countdown(frame.timer),
            ));
        }
        draws.extend(
            stationary
                .into_iter()
                .map(|figure| sprite(figure.order, ShaftSprite::Effect(figure))),
        );
        draws.extend(
            actors
                .overlay
                .map(|figure| sprite(figure.order, ShaftSprite::Overlay(figure.origin))),
        );
        draws.extend(dust_draw(dust));
        draws.extend(actors.vents.into_iter().map(|(facing, look, figure)| {
            sprite(figure.order, ShaftSprite::Vent(facing, look, figure.origin))
        }));
        let ShaftPicture::Prepare(draws) = opportunity.compose(draws) else {
            return Ok(());
        };
        self.room_video.prepare_shaft_picture(turn, draws, content)
    }

    fn shaft_body_draws(
        &self,
        preparation: ShaftPreparation,
        view: Position,
        body: Option<BodyDraws>,
        held: Option<BodyDraws>,
    ) -> Vec<ShaftDraw> {
        let standing = preparation
            .includes(ShaftPictureOrder::Body(BodyChoice::Standing))
            .then(|| {
                StandingFrame::from_locked(
                    &self.samus,
                    view,
                    self.passage.room.entry.view.transform(),
                )
            });
        [
            body.map(|body| {
                sprite(
                    ShaftPictureOrder::Body(BodyChoice::Ordinary),
                    ShaftSprite::Body(body),
                )
            }),
            standing.map(|body| {
                sprite(
                    ShaftPictureOrder::Body(BodyChoice::Standing),
                    ShaftSprite::Standing(body),
                )
            }),
            held.map(|body| sprite(ShaftPictureOrder::HeldBody, ShaftSprite::Body(body))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

const fn sprite(order: ShaftPictureOrder, draw: ShaftSprite) -> ShaftDraw {
    ShaftContribution::Sprite { order, draw }
}
