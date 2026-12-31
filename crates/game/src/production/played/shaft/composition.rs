use crate::production::blackout::StandingFrame;
use crate::production::played::frame::{OrdinaryCandidate, OrdinaryReceivers};
use crate::production::played::room_video::RoomVideo;
use crate::production::played::{
    BodyPictures, Content, Fault, RoomBody, ShaftPictureSink, State,
    ridley_picture::{Spans, SpriteWork},
    samus_picture,
    station::Enemies,
};
use crate::production::systems::shaft_picture::{
    ShaftDraw, ShaftSprite, countdown_draw, dust_draw,
};
use actors::shaft::{ActorPictures, ShaftDrawViews, ShownOverlay, VentDrawing, VentPicture};
use actors::vent::figures::VentDrawStyle;
use render::sprite::{SpriteActorDepth, SpriteArtBase, SpriteClip, SpriteRank};
use render::{ColourOwner, OwnerSets};

use actors::shaft::look::AlternatingLook;
use actors::shaft::picture::{
    BodyChoice, DrawView, OverlayVisit, PreScrollView, ShaftContribution, ShaftPictureOpportunity,
    ShaftPictureOrder, ShaftPreparation, ShaftRoute,
};
use effects::quake::ActorShake;
use hud::CountdownPicture;
use types::{Pair, Parts, Position};

pub(in crate::production::played) struct ShaftWork<'a> {
    pub(in crate::production::played) room_video: &'a mut RoomVideo,
    pub(in crate::production::played) sink: ShaftPictureSink,
    pub(in crate::production::played) enemies: &'a mut Enemies,
    pub(in crate::production::played) content: &'a Content,
    pub(in crate::production::played) sets: &'a OwnerSets,
}

const fn vent_style(depth: SpriteActorDepth) -> VentDrawStyle {
    VentDrawStyle {
        depth,
        rank: SpriteRank::of::<0>(),
        owner: ColourOwner::Common,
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
    pub(in crate::production::played) body: RoomBody,
    pub(in crate::production::played) samus_turn: Option<&'a mut player::PlayerReport>,
}

fn pixel_view(view: Position) -> Pair<types::Px> {
    Pair {
        x: view.x.pixel(),
        y: view.y.pixel(),
    }
}

fn shaft_dust(
    preparation: ShaftPreparation,
    samus_turn: Option<&mut player::PlayerReport>,
    view: Pair<types::Px>,
    content: &Content,
) -> Result<player::appearance::DustPlacement, Fault> {
    Ok(preparation
        .visit(ShaftPictureOrder::Dust, || {
            super::dust::advance(samus_turn, view, content)
        })
        .transpose()?
        .unwrap_or(player::appearance::DustPlacement::None))
}

pub(in crate::production::played) struct SampledPicture {
    pub(in crate::production::played) sink: ShaftPictureSink,
    pub(in crate::production::played) platform: Option<AlternatingLook>,
    pub(in crate::production::played) draws: Vec<ShaftDraw>,
}

impl OrdinaryReceivers<'_> {
    pub(in crate::production::played) fn play_body_picture(
        &self,
        candidate: &OrdinaryCandidate,
        view: Position,
    ) -> Result<RoomBody, Fault> {
        let route = self.turn.passing.timing.ordinary_route();
        let opportunity = self
            .state
            .shaft_picture_opportunity(route, &candidate.enemies);
        let when = route.ordinary_draw(|| samus_picture::DrawFrame::new(view, self.turn.inputs));
        let body = self.state.ordinary_fight_body(
            &candidate.player.report,
            samus_picture::OrdinaryBodyFrame {
                protection: candidate.health.protection_drawn,
                shaft_picture: opportunity,
                draw: when,
            },
            self.content,
        )?;
        Ok(RoomBody {
            pictures: BodyPictures {
                ordinary: body,
                held: None,
            },
            shaft_picture: opportunity,
        })
    }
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

    pub(in crate::production::played) fn assemble_play_picture(
        &self,
        mut work: SpriteWork<'_>,
        hud: &hud::HudState,
        frame: PictureFrame<'_>,
    ) -> Result<Spans, Fault> {
        Self::queue_ridley_ribs(work.room_video, work.enemies, work.content)?;
        let refresh = frame.refresh;
        let ordinary = self.prepare_play_sprites(&mut work, frame)?;
        work.sinks
            .display
            .receive((), || work.room_video.prepare_play_hud(hud))?;
        work.enemies.shake_ridley(refresh);
        Ok(ordinary)
    }

    fn prepare_play_sprites(
        &self,
        work: &mut SpriteWork<'_>,
        frame: PictureFrame<'_>,
    ) -> Result<Spans, Fault> {
        if work.enemies.shaft.is_some() {
            let shaft = ShaftWork {
                room_video: work.room_video,
                sink: work.sinks.shaft,
                enemies: work.enemies,
                content: work.content,
                sets: self.passage.room.owner_sets(work.content)?,
            };
            self.prepare_shaft_picture(shaft, frame)?;
            Ok(Spans::default())
        } else {
            self.write_ordinary_sprites(
                SpriteWork {
                    room_video: work.room_video,
                    sinks: work.sinks,
                    enemies: work.enemies,
                    content: work.content,
                },
                frame.body.pictures.ordinary.as_deref(),
                frame.view,
            )
        }
    }

    pub(in crate::production::played) fn prepare_passage_shaft(
        &self,
        work: ShaftWork<'_>,
        samus: player::movement::Samus,
        draw: samus_picture::DrawFrame,
    ) -> Result<(), Fault> {
        let opportunity = self.shaft_picture_opportunity(ShaftRoute::Passage, work.enemies);
        let ShaftPictureOpportunity::Prepare(_) = opportunity else {
            return Ok(());
        };
        let view = draw.camera;
        let pictures = self
            .passage_shaft_body(samus, draw, work.content)?
            .map(|bodies| BodyPictures {
                ordinary: bodies.ordinary,
                held: Some(bodies.held),
            })
            .unwrap_or_default();
        let frame = PictureFrame {
            view,
            shake: effects::quake::drawn_offset(work.enemies.quake, effects::quake::Time::Running),
            refresh: ActorShake::Unasked,
            timer: CountdownPicture::Absent,
            body: RoomBody {
                pictures,
                shaft_picture: opportunity,
            },
            samus_turn: None,
        };
        self.prepare_shaft_picture(work, frame)
    }

    fn prepare_shaft_picture(
        &self,
        work: ShaftWork<'_>,
        frame: PictureFrame<'_>,
    ) -> Result<(), Fault> {
        let ShaftPictureOpportunity::Prepare(preparation) = frame.body.shaft_picture else {
            return Ok(());
        };
        let content = work.content;
        let actors = self.shaft_actor_pictures(work.enemies, content, &frame)?;
        let pictures = frame.body.pictures;
        let shaft = work.enemies.shaft.as_mut().ok_or(Fault::Escape)?;
        let turn = work.enemies.shaft_actors.ok_or(Fault::Escape)?;
        let effects = content.shaft_burst_art.as_ref().ok_or(Fault::Escape)?;
        let view = pixel_view(frame.view);
        let stationary = shaft.effect_pictures(effects, view, frame.shake)?;
        let dust = shaft_dust(preparation, frame.samus_turn, view, content)?;
        let draws = self
            .shaft_body_draws(preparation, frame.view, pictures)
            .chain(countdown_draw(frame.timer))
            .chain(
                stationary
                    .into_iter()
                    .map(|figure| sprite(figure.order, ShaftSprite::Effect(figure))),
            )
            .chain(
                actors
                    .overlay
                    .map(|figure| sprite(figure.order, ShaftSprite::Overlay(figure))),
            )
            .chain(dust_draw(dust))
            .chain(actors.vents.into_iter().map(vent_draw));
        let sampled = SampledPicture {
            sink: work.sink,
            platform: turn.lights.and_then(|lights| lights.platform),
            draws: preparation.compose(draws.collect()),
        };
        let room_video = work.room_video;
        room_video.prepare_shaft_picture(sampled, content, work.sets)
    }

    fn shaft_actor_pictures(
        &self,
        enemies: &mut Enemies,
        content: &Content,
        frame: &PictureFrame<'_>,
    ) -> Result<ActorPictures, Fault> {
        let turn = enemies.shaft_actors.ok_or(Fault::Escape)?;
        let art = &content.graphics.as_ref().ok_or(Fault::Escape)?.shaft;
        ActorPictures::resolve(
            enemies.actors.as_mut().ok_or(Fault::Escape)?,
            ShownOverlay {
                turn,
                radius: art.overlay_radius,
            },
            &enemies.frame.as_ref().ok_or(Fault::Escape)?.turns,
            &VentDrawing {
                views: ShaftDrawViews {
                    before: PreScrollView(self.vent_camera().into()),
                    draw: DrawView(pixel_view(frame.view).into()),
                    refresh: frame.refresh,
                },
                content: &content.vent_content,
                style: vent_style(content.depths.vent),
            },
        )
        .ok_or(Fault::Escape)
    }

    fn standing_frame(&self, view: Position) -> StandingFrame {
        StandingFrame::from_locked(
            &self.samus,
            view,
            self.passage.room.entry.view.room.transform,
        )
    }

    fn shaft_body_draws(
        &self,
        preparation: ShaftPreparation,
        view: Position,
        BodyPictures { ordinary, held }: BodyPictures,
    ) -> impl Iterator<Item = ShaftDraw> {
        let standing_order = ShaftPictureOrder::Body(BodyChoice::Standing);
        let ordinary_order = ShaftPictureOrder::Body(BodyChoice::Ordinary);
        let standing = preparation.visit(standing_order, || self.standing_frame(view));
        [
            ordinary.map(|figure| sprite(ordinary_order, ShaftSprite::Body(figure))),
            standing.map(|figure| sprite(standing_order, ShaftSprite::Standing(figure))),
            held.map(|figure| sprite(ShaftPictureOrder::HeldBody, ShaftSprite::Body(figure))),
        ]
        .into_iter()
        .flatten()
    }
}

fn vent_draw(VentPicture { slot, request }: VentPicture) -> ShaftDraw {
    sprite(ShaftPictureOrder::Vent(slot), ShaftSprite::Vent(request))
}

const fn sprite(order: ShaftPictureOrder, draw: ShaftSprite) -> ShaftDraw {
    ShaftContribution::Sprite { order, draw }
}
