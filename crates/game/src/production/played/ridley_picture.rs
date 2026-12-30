use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::ActorFault;
use actors::bosses::ridley::picture::BodyView;
use core::ops::Range;
use effects::quake::QuakeDuration;

use actors::bosses::ridley::picture::{HisPicture, RoomAsDrawn, SideDraws};
use actors::population::roster::{RoomActor, StationActors};
use render::sprite::{SpriteDrawRequest, SpriteRequestIndex};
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

fn write_all(batch: &mut NmiBatch, draws: &SideDraws) -> Result<Option<Range<usize>>, Fault> {
    let written = draws
        .requests()
        .iter()
        .map(|draw| appended(batch, draw))
        .collect::<Result<Vec<Range<usize>>, Fault>>()?;
    Ok(written
        .into_iter()
        .enumerate()
        .rfind(|&(index, _)| draws.is_attached_door(SpriteRequestIndex(index)))
        .map(|(_, slots)| slots))
}

fn appended(batch: &mut NmiBatch, draw: &SpriteDrawRequest) -> Result<Range<usize>, Fault> {
    let start = batch.sprites;
    batch.append_sprite_request(draw).map_err(Fault::Sprites)?;
    Ok(batch.sprite_slots_from(start))
}

#[derive(Default)]
pub(super) struct Spans {
    pub(super) samus: Option<Range<usize>>,
    pub(super) door: Option<Range<usize>>,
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
    pub(super) sinks: super::PictureSinks,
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
            sinks: frame.sinks,
            enemies,
            content: frame.content,
        }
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
        let late = late_room(enemies, view, content);
        let drawing = run.ridley.drawing(&content.ridley);
        let picture = HisPicture {
            parts: run.parts,
            order: run.ridley.picture_order(),
            body: drawing.ridley,
            baby: drawing.baby,
        };
        let early = self.early_room(content);
        let clock = &mut enemies
            .actors
            .as_mut()
            .and_then(StationActors::ridley_mut)
            .ok_or(Fault::Actor(ActorFault::STATION_STATE))?
            .clock;
        Ok(Some(OrdinaryActorDraws {
            early: picture.early_draws(art, early),
            body: picture
                .clocked_body_draw(
                    art,
                    BodyView {
                        view: late.view,
                        depth: content.depths.ridley,
                    },
                    clock,
                )
                .ok_or(Fault::Actor(ActorFault::RIDLEY_PICTURE))?
                .requests,
            late: picture.late_draws(art, late),
        }))
    }

    pub(super) fn write_ordinary_sprites(
        &self,
        SpriteWork {
            room_video,
            sinks,
            enemies,
            content,
        }: SpriteWork<'_>,
        samus: Option<&[player::appearance::BodyDraw]>,
        view: Position,
    ) -> Result<Spans, Fault> {
        let sampled = self.ordinary_actor_draws(view, enemies, content)?;
        sinks.display.receive(Spans::default(), || {
            Self::encode_ordinary_sprites(room_video, samus, sampled, sinks.ridley_body)
        })
    }

    fn encode_ordinary_sprites(
        room_video: &mut RoomVideo,
        samus: Option<&[player::appearance::BodyDraw]>,
        sampled: Option<OrdinaryActorDraws>,
        sink: super::RidleyBodySink,
    ) -> Result<Spans, Fault> {
        if sampled.is_none() && samus.is_none() {
            Ok(Spans::default())
        } else {
            let OrdinaryActorDraws { early, body, late } = sampled.unwrap_or_default();
            room_video.begin_ordinary_sprites();
            let early_door = write_all(&mut room_video.video.batch, &early)?;
            let visible = samus
                .map(|figure| room_video.append_ordinary_body(figure))
                .transpose()?;
            let batch = &mut room_video.video.batch;
            sink.write(batch, &body).map_err(Fault::Sprites)?;
            let late_door = write_all(batch, &late)?;
            Ok(Spans {
                samus: visible,
                door: late_door.or(early_door),
            })
        }
    }
}

#[cfg(test)]
mod tests;
