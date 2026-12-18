use super::actor_picture::{ActorPictures, participation, room_point};
use crate::production::blackout::StandingFrame;
use crate::production::played::Inputs;
use crate::production::played::room_video::RoomVideo;
use crate::production::played::{
    Content, Fault, ShaftPictureSink, State,
    ridley_picture::Spans,
    samus_picture::{self, BodyDraws},
    station::Enemies,
};
use crate::production::systems::shaft_picture::{
    ShaftDraw, ShaftSprite, countdown_draw, dust_draw,
};
use actors::ceres::AlternatingLook;
use actors::ceres::picture::{
    BodyChoice, DrawView, PreScrollView, ShaftContribution, ShaftPictureOpportunity,
    ShaftPictureOrder, ShaftPreparation, ShaftRoute,
};
use effects::quake::ActorShake;
use hud::CountdownPicture;
use types::{Pair, Parts, Position};

pub(in crate::production::played) struct PictureFrame<'a> {
    pub(in crate::production::played) view: Position,
    pub(in crate::production::played) shake: effects::quake::Offset,
    pub(in crate::production::played) refresh: ActorShake,
    pub(in crate::production::played) timer: CountdownPicture,
    pub(in crate::production::played) body: Option<BodyDraws>,
    pub(in crate::production::played) held_body: Option<BodyDraws>,
    pub(in crate::production::played) samus_turn: Option<&'a mut player::PlayerReport>,
}

struct SampledPicture {
    platform: Option<AlternatingLook>,
    draws: Vec<ShaftDraw>,
}

impl State {
    fn shaft_picture_opportunity(
        &self,
        route: ShaftRoute,
        enemies: &Enemies,
    ) -> ShaftPictureOpportunity {
        ShaftPictureOpportunity::for_turn(
            route,
            enemies.shaft_actors.is_some().into(),
            self.elevator_lock(),
        )
    }

    pub(in crate::production::played) fn play_body_picture(
        &self,
        (her, health, view): (&player::PlayerReport, player::health::PlayedFrame, Position),
        (enemies, timing): (&Enemies, super::super::passage::Timing),
        (inputs, content): (&Inputs, &Content),
    ) -> Result<(Option<BodyDraws>, ShaftPictureOpportunity), Fault> {
        let route = ShaftRoute::Play(timing.work_begun.began().into());
        let opportunity = self.shaft_picture_opportunity(route, enemies);
        let when = route.ordinary_draw(|| samus_picture::DrawFrame::new(view, inputs));
        let body = self.ordinary_fight_body(
            samus_picture::OrdinaryBodyFrame {
                her,
                health,
                shaft_picture: opportunity,
                draw: when,
            },
            content,
        )?;
        Ok((body, opportunity))
    }

    pub(in crate::production::played) fn assemble_play_picture(
        &self,
        (room_video, sink): (&mut RoomVideo, ShaftPictureSink),
        (enemies, content): (&mut Enemies, &Content),
        (hud, opportunity, frame): (&hud::HudState, ShaftPictureOpportunity, PictureFrame<'_>),
    ) -> Result<Spans, Fault> {
        Self::queue_ridley_ribs(room_video, enemies, content)?;
        let refresh = frame.refresh;
        let ordinary = if enemies.shaft.is_some() {
            self.prepare_shaft_picture(
                (room_video, sink),
                (enemies, content),
                (opportunity, frame),
            )?;
            Spans {
                samus: None,
                door: None,
            }
        } else {
            self.write_ordinary_sprites(
                room_video,
                (frame.body.as_ref(), frame.view),
                (
                    enemies,
                    content,
                    crate::exact::encode::sprites::RidleyBodySink::Encode,
                ),
            )?
        };
        room_video.prepare_play_hud(hud)?;
        enemies.shake_ridley(refresh);
        Ok(ordinary)
    }

    pub(in crate::production::played) fn prepare_passage_shaft_picture(
        &self,
        (room_video, sink): (&mut RoomVideo, ShaftPictureSink),
        (enemies, content): (&mut Enemies, &Content),
        (view, samus, inputs): (Position, player::movement::Samus, &Inputs),
    ) -> Result<(), Fault> {
        let opportunity = self.shaft_picture_opportunity(ShaftRoute::Passage, enemies);
        let ShaftPictureOpportunity::Prepare(_) = opportunity else {
            return Ok(());
        };
        let (body, held_body) =
            self.passage_shaft_body(samus, samus_picture::DrawFrame::new(view, inputs), content)?;
        let frame = PictureFrame {
            view,
            shake: effects::quake::drawn_offset(enemies.quake, effects::quake::Time::Running),
            refresh: ActorShake::Unasked,
            timer: CountdownPicture::Absent,
            body,
            held_body,
            samus_turn: None,
        };
        self.prepare_shaft_picture((room_video, sink), (enemies, content), (opportunity, frame))
    }

    fn prepare_shaft_picture(
        &self,
        (room_video, sink): (&mut RoomVideo, ShaftPictureSink),
        (enemies, content): (&mut Enemies, &Content),
        (opportunity, frame): (ShaftPictureOpportunity, PictureFrame<'_>),
    ) -> Result<(), Fault> {
        let ShaftPictureOpportunity::Prepare(preparation) = opportunity else {
            return Ok(());
        };
        let sampled = self.sample_shaft_picture(enemies, (preparation, frame), content)?;
        sink.write(|| room_video.prepare_shaft_picture(sampled.platform, sampled.draws, content))
    }

    fn sample_shaft_picture(
        &self,
        enemies: &mut Enemies,
        (preparation, frame): (ShaftPreparation, PictureFrame<'_>),
        content: &Content,
    ) -> Result<SampledPicture, Fault> {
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
                turn.vent
                    .and_then(actors::ceres::VentTurn::mounted)
                    .map(|result| (turn.at, participation(result)))
            });
        let actors = ActorPictures::resolve(
            &mut shaft.actor_clocks,
            (turn, art.overlay_radius),
            shaft.vents.iter().copied().zip(vent_turns),
            (
                PreScrollView(room_point(self.vent_camera())),
                DrawView(room_point(view)),
                frame.refresh,
            ),
        );
        let stationary = shaft.effect_pictures(effects, view, frame.shake)?;
        let dust = preparation
            .visit(ShaftPictureOrder::Dust, || {
                super::dust::advance(frame.samus_turn, view, content)
            })
            .transpose()?
            .unwrap_or(super::dust::Placement::None);
        let mut draws =
            self.shaft_body_draws(preparation, frame.view, (frame.body, frame.held_body));
        draws.extend(countdown_draw(frame.timer));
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
        Ok(SampledPicture {
            platform: turn.lights.and_then(|lights| lights.platform),
            draws: preparation.compose(draws),
        })
    }

    fn shaft_body_draws(
        &self,
        preparation: ShaftPreparation,
        view: Position,
        (body, held): (Option<BodyDraws>, Option<BodyDraws>),
    ) -> Vec<ShaftDraw> {
        let standing = preparation.visit(ShaftPictureOrder::Body(BodyChoice::Standing), || {
            StandingFrame::from_locked(&self.samus, view, self.passage.room.entry.view.transform())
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
