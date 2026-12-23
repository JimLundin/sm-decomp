use crate::production::blackout::StandingFrame;
use crate::production::played::Inputs;
use crate::production::played::room_video::RoomVideo;
use crate::production::played::{
    Content, Fault, OrdinaryBody, ShaftPictureSink, State, ridley_picture::Spans, samus_picture,
    station::Enemies,
};
use crate::production::systems::shaft_picture::{
    ShaftDraw, ShaftSprite, countdown_draw, dust_draw,
};
use actors::shaft::{ActorPictures, ShaftDrawViews};
use actors::vent::figures::VentDrawStyle;
use data::assets::actors::SpriteRow;
use render::sprite::{SpriteActorDepth, SpriteArtBase, SpriteClip, SpriteColourRow, SpriteRank};

use actors::shaft::look::AlternatingLook;
use actors::shaft::picture::{
    BodyChoice, DrawView, OverlayVisit, PreScrollView, ShaftContribution, ShaftPictureOpportunity,
    ShaftPictureOrder, ShaftPreparation, ShaftRoute,
};
use effects::quake::ActorShake;
use hud::CountdownPicture;
use player::appearance::BodyDraw;
use types::{Pair, Parts, Position};

const fn vent_style(depth: SpriteActorDepth) -> VentDrawStyle {
    const COMMON: SpriteColourRow =
        SpriteColourRow::new(SpriteRow::COMMON.get()).expect("common sprite row");
    VentDrawStyle {
        depth,
        rank: SpriteRank::of::<0>(),
        colour_row: COMMON,
        art_base: SpriteArtBase::ZERO,
        placing: render::budget::Placing::Wrapping,
        clip: SpriteClip::Sinks,
    }
}

pub(in crate::production::played) struct PictureFrame<'a> {
    pub(in crate::production::played) view: Position,
    pub(in crate::production::played) shake: effects::quake::Offset,
    pub(in crate::production::played) refresh: ActorShake,
    pub(in crate::production::played) timer: CountdownPicture,
    pub(in crate::production::played) body: Option<Vec<BodyDraw>>,
    pub(in crate::production::played) held_body: Option<Vec<BodyDraw>>,
    pub(in crate::production::played) samus_turn: Option<&'a mut player::PlayerReport>,
}

struct SampledPicture<'art> {
    platform: Option<AlternatingLook>,
    draws: Vec<ShaftDraw<'art>>,
}

impl State {
    const fn shaft_picture_opportunity(
        &self,
        route: ShaftRoute,
        enemies: &Enemies,
    ) -> ShaftPictureOpportunity {
        ShaftPictureOpportunity::for_turn(
            route,
            OverlayVisit::from_turn(enemies.shaft_actors),
            self.elevator_lock(),
        )
    }

    pub(in crate::production::played) fn play_body_picture(
        &self,
        (her, health, view): (&player::PlayerReport, player::health::PlayedFrame, Position),
        (enemies, timing): (&Enemies, super::super::passage::Timing),
        (inputs, content): (&Inputs, &Content),
    ) -> Result<OrdinaryBody, Fault> {
        let route = timing.ordinary_route();
        let opportunity = self.shaft_picture_opportunity(route, enemies);
        let when = route.ordinary_draw(|| samus_picture::DrawFrame::new(view, inputs));
        let body = self.ordinary_fight_body(
            her,
            samus_picture::OrdinaryBodyFrame {
                protection: health.protection_drawn,
                shaft_picture: opportunity,
                draw: when,
            },
            content,
        )?;
        Ok(OrdinaryBody {
            drawn: body,
            shaft_picture: opportunity,
        })
    }

    pub(in crate::production::played) fn assemble_play_picture(
        &self,
        (room_video, sinks): (&mut RoomVideo, super::super::PictureSinks),
        (enemies, content): (&mut Enemies, &Content),
        (hud, opportunity, frame): (&hud::HudState, ShaftPictureOpportunity, PictureFrame<'_>),
    ) -> Result<Spans, Fault> {
        Self::queue_ridley_ribs(room_video, enemies, content)?;
        let refresh = frame.refresh;
        let ordinary = if enemies.shaft.is_some() {
            self.prepare_shaft_picture(
                (room_video, sinks.shaft),
                (enemies, content),
                (opportunity, frame),
            )?;
            Spans::default()
        } else {
            self.write_ordinary_sprites(
                room_video,
                (frame.body.as_deref(), frame.view),
                (enemies, content, sinks),
            )?
        };
        sinks
            .display
            .receive((), || room_video.prepare_play_hud(hud))?;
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
        let (body, held_body) = self
            .passage_shaft_body(samus, samus_picture::DrawFrame::new(view, inputs), content)?
            .map(|bodies| (bodies.ordinary, Some(bodies.held)))
            .unwrap_or_default();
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

    fn sample_shaft_picture<'art>(
        &self,
        enemies: &mut Enemies,
        (preparation, frame): (ShaftPreparation, PictureFrame<'_>),
        content: &'art Content,
    ) -> Result<SampledPicture<'art>, Fault> {
        let shaft = enemies.shaft.as_mut().ok_or(Fault::Escape)?;
        let turn = enemies.shaft_actors.ok_or(Fault::Escape)?;
        let art = &content.graphics.as_ref().ok_or(Fault::Escape)?.shaft;
        let effects = content.shaft_burst_art.as_ref().ok_or(Fault::Escape)?;
        let view = Pair {
            x: frame.view.x.pixel(),
            y: frame.view.y.pixel(),
        };
        let actors = ActorPictures::resolve(
            enemies.actors.as_mut().ok_or(Fault::Escape)?,
            (turn, art.overlay_radius),
            &enemies.frame.as_ref().ok_or(Fault::Escape)?.turns,
            (
                ShaftDrawViews {
                    before: PreScrollView(self.vent_camera().into()),
                    draw: DrawView(view.into()),
                    refresh: frame.refresh,
                },
                (&content.vent_content, |_| vent_style(content.depths.vent)),
            ),
        )
        .ok_or(Fault::Escape)?;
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
                .map(|figure| sprite(figure.order, ShaftSprite::Overlay(figure))),
        );
        draws.extend(dust_draw(dust));
        draws.extend(actors.vents.into_iter().map(|(slot, request)| {
            sprite(ShaftPictureOrder::Vent(slot), ShaftSprite::Vent(request))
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
        (body, held): (Option<Vec<BodyDraw>>, Option<Vec<BodyDraw>>),
    ) -> Vec<ShaftDraw<'static>> {
        let standing = preparation.visit(ShaftPictureOrder::Body(BodyChoice::Standing), || {
            StandingFrame::from_locked(&self.samus, view, self.passage.room.entry.view.transform())
        });
        [
            body.map(|figure| {
                sprite(
                    ShaftPictureOrder::Body(BodyChoice::Ordinary),
                    ShaftSprite::Body(figure),
                )
            }),
            standing.map(|figure| {
                sprite(
                    ShaftPictureOrder::Body(BodyChoice::Standing),
                    ShaftSprite::Standing(figure),
                )
            }),
            held.map(|figure| sprite(ShaftPictureOrder::HeldBody, ShaftSprite::Body(figure))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

const fn sprite(order: ShaftPictureOrder, draw: ShaftSprite<'_>) -> ShaftDraw<'_> {
    ShaftContribution::Sprite { order, draw }
}
