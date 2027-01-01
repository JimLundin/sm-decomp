use crate::exact::sprites::requests::span;
use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::ActorFault;
use actors::bosses::ridley::picture::{BodyView, RidleyPictureContent};
use core::ops::Range;
use effects::quake::QuakeDuration;

use actors::bosses::ridley::picture::{HisPicture, RoomAsDrawn, SideDraws};
use actors::population::roster::{RoomActor, StationActors};
use render::OwnerSets;
use render::sprite::{SpriteDrawRequest, SpriteFrameOrder, SpriteLayer, SpriteRequestIndex};
use types::{Pair, Parts, Position, Px};

use super::{Content, Fault, State, station::Enemies};
use crate::state::video::NmiBatch;

fn door_beside(actors: &StationActors, program: &actors::door::DoorProgram) -> Option<Pair<Px>> {
    let RoomActor::Door(door) = actors.room_actors().next()? else {
        return None;
    };
    door.position_beside_ridley(program)
}

fn pixels(view: Position) -> Pair<Px> {
    Pair {
        x: view.x.pixel(),
        y: view.y.pixel(),
    }
}

fn body_request(group: &player::appearance::BodyDraw) -> Result<SpriteDrawRequest, Fault> {
    let drawing = group.sprite_group().ok_or(Fault::Sprites(
        crate::production::sprite_budget::Refusal::Pieces,
    ))?;
    Ok(drawing.request())
}

fn door_index(draws: &SideDraws, base: usize) -> Option<usize> {
    (0..draws.requests().len())
        .rfind(|&index| draws.is_attached_door(SpriteRequestIndex(index)))
        .map(|index| base.saturating_add(index))
}

#[derive(Default)]
pub(super) struct Spans {
    pub(super) samus: Option<Range<usize>>,
    pub(super) door: Option<Range<usize>>,
}

impl Spans {
    fn from_requests(
        frame: &render::sprite::SpriteFrame,
        samus: Option<Range<usize>>,
        door: Option<usize>,
    ) -> Result<Self, Fault> {
        Ok(Spans {
            samus: samus
                .map(|visible| span(frame, visible))
                .transpose()
                .map_err(Fault::Sprites)?,
            door: door
                .map(|index| span(frame, index..index.saturating_add(1)))
                .transpose()
                .map_err(Fault::Sprites)?,
        })
    }
}

#[derive(Default)]
struct OrdinaryActorDraws {
    early: SideDraws,
    body: Vec<SpriteDrawRequest>,
    late: SideDraws,
}

fn late_room(enemies: &Enemies, view: Position, content: &Content) -> RoomAsDrawn {
    let after = enemies
        .actors
        .as_ref()
        .and_then(|actors| door_beside(actors, &content.door_program));
    let QuakeDuration(late_shaking) = enemies.quake.remaining();
    RoomAsDrawn {
        view: pixels(view),
        door: after,
        shaking: late_shaking,
    }
}

pub(super) struct SpriteWork<'a> {
    pub(super) room_video: &'a mut RoomVideo,
    pub(super) display: super::RoomDisplay,
    pub(super) enemies: &'a mut Enemies,
    pub(super) content: &'a Content,
}

impl SpriteWork<'_> {
    pub(super) const fn new<'work>(
        frame: &'work mut super::frame::RoomTurnFrame<'_>,
        enemies: &'work mut Enemies,
    ) -> SpriteWork<'work> {
        SpriteWork {
            room_video: frame.room_video,
            display: frame.display,
            enemies,
            content: frame.content,
        }
    }
}

fn his_picture(
    run: &actors::bosses::ridley::RidleyRun,
    content: &actors::bosses::ridley::waking::RidleyContent,
) -> HisPicture {
    let drawing = run.ridley.drawing(content);
    HisPicture {
        parts: run.parts,
        order: run.ridley.picture_order(),
        body: drawing.ridley,
        baby: drawing.baby,
    }
}

impl State {
    fn early_room(&self, content: &Content) -> RoomAsDrawn {
        let QuakeDuration(early_shaking) = self.quake.remaining();
        RoomAsDrawn {
            view: self.vent_camera(),
            door: door_beside(&self.station.actors, &content.door_program),
            shaking: early_shaking,
        }
    }

    fn ordinary_actor_draws(
        &self,
        view: Position,
        enemies: &mut Enemies,
        content: &Content,
    ) -> Result<Option<OrdinaryActorDraws>, Fault> {
        let Some((art, run)) = content.ridley_picture.as_ref().zip(enemies.ridley.as_ref()) else {
            return Ok(None);
        };
        let drawing_content = RidleyPictureContent {
            art,
            owners: content.ceres_colours.owners,
        };
        let late = late_room(enemies, view, content);
        let picture = his_picture(run, &content.ridley);
        let early = self.early_room(content);
        let clock = &mut enemies
            .actors
            .as_mut()
            .and_then(StationActors::ridley_mut)
            .ok_or(Fault::Actor(ActorFault::STATION_STATE))?
            .clock;
        Ok(Some(OrdinaryActorDraws {
            early: picture.early_draws(drawing_content, early),
            body: picture
                .clocked_body_draw(
                    drawing_content,
                    BodyView {
                        view: late.view,
                        depth: content.depths.ridley,
                    },
                    clock,
                )
                .ok_or(Fault::Actor(ActorFault::RIDLEY_PICTURE))?
                .requests,
            late: picture.late_draws(drawing_content, late),
        }))
    }

    pub(super) fn write_ordinary_sprites(
        &self,
        SpriteWork {
            room_video,
            display,
            enemies,
            content,
        }: SpriteWork<'_>,
        samus: Option<&[player::appearance::BodyDraw]>,
        view: Position,
    ) -> Result<Spans, Fault> {
        let sampled = self.ordinary_actor_draws(view, enemies, content)?;
        display.receive(Spans::default(), || {
            Self::prepare_ordinary_sprites(
                room_video,
                samus,
                sampled,
                self.passage.room.owner_sets(content)?,
            )
        })
    }

    fn prepare_ordinary_sprites(
        room_video: &mut RoomVideo,
        samus: Option<&[player::appearance::BodyDraw]>,
        sampled: Option<OrdinaryActorDraws>,
        sets: &OwnerSets,
    ) -> Result<Spans, Fault> {
        if sampled.is_none() && samus.is_none() {
            return Ok(Spans::default());
        }
        room_video.prepare_ordinary_sprites(|batch, table| {
            Self::encode_ordinary_sprites((batch, table), samus, sampled.unwrap_or_default(), sets)
        })
    }

    fn encode_ordinary_sprites(
        (batch, table): (&mut NmiBatch, &mut render::sprite::SpriteTable),
        samus: Option<&[player::appearance::BodyDraw]>,
        OrdinaryActorDraws { early, body, late }: OrdinaryActorDraws,
        sets: &OwnerSets,
    ) -> Result<Spans, Fault> {
        let early_door = door_index(&early, 0);
        let start = early.requests().len();
        let player = samus
            .into_iter()
            .flatten()
            .map(body_request)
            .collect::<Result<Vec<_>, _>>()?;
        let visible = start..start.saturating_add(player.len());
        let layers = [SpriteLayer::ActorsDuringTurns, SpriteLayer::Samus]
            .into_iter()
            .chain(body.first().map(|request| request.layer))
            .chain([SpriteLayer::ActorsLast]);
        let order = SpriteFrameOrder::new(layers.collect())
            .ok_or(Fault::Actor(ActorFault::RIDLEY_PICTURE))?;
        let door = door_index(&late, visible.end.saturating_add(body.len())).or(early_door);
        let requests = early
            .into_requests()
            .into_iter()
            .chain(player)
            .chain(body)
            .chain(late.into_requests())
            .collect::<Vec<_>>();
        let frame = render::sprite::frame(batch.sprites.rules(), sets, &order, &requests)
            .map_err(crate::production::sprite_budget::Refusal::NoOwnerSet)
            .map_err(Fault::Sprites)?;
        let spans = Spans::from_requests(&frame, samus.map(|_| visible), door)?;
        crate::exact::sprites::table::apply(table, &frame, None).map_err(Fault::Sprites)?;
        batch
            .reserve_sprites(frame.next())
            .map_err(Fault::Sprites)?;
        batch.stage_oam(&crate::exact::sprites::table::encode(table, &batch.oam));
        Ok(spans)
    }
}

#[cfg(test)]
mod tests;
