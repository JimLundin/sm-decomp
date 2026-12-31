use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::ActorFault;
use actors::bosses::ridley::picture::{BodyView, RidleyPictureContent};
use core::ops::Range;
use effects::quake::QuakeDuration;

use actors::bosses::ridley::picture::{HisPicture, RoomAsDrawn, SideDraws};
use actors::population::roster::{RoomActor, StationActors};
use render::OwnerSets;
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

fn write_all(
    batch: &mut NmiBatch,
    sets: &OwnerSets,
    draws: &SideDraws,
) -> Result<Option<Range<usize>>, Fault> {
    let written = draws
        .requests()
        .iter()
        .map(|draw| appended(batch, sets, draw))
        .collect::<Result<Vec<Range<usize>>, Fault>>()?;
    Ok(written
        .into_iter()
        .enumerate()
        .rfind(|&(index, _)| draws.is_attached_door(SpriteRequestIndex(index)))
        .map(|(_, slots)| slots))
}

fn appended(
    batch: &mut NmiBatch,
    sets: &OwnerSets,
    draw: &SpriteDrawRequest,
) -> Result<Range<usize>, Fault> {
    let start = batch.sprites.used;
    batch
        .append_sprite_request(sets, draw)
        .map_err(Fault::Sprites)?;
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

struct OrdinarySpriteEncoding<'a> {
    sink: super::RidleyBodySink,
    sets: &'a OwnerSets,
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

fn append_body(
    batch: &mut NmiBatch,
    figure: &[player::appearance::BodyDraw],
) -> Result<Range<usize>, Fault> {
    let start = batch.sprites.used;
    batch.append_body(figure).map_err(Fault::Sprites)?;
    Ok(batch.sprite_slots_from(start))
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
            sinks,
            enemies,
            content,
        }: SpriteWork<'_>,
        samus: Option<&[player::appearance::BodyDraw]>,
        view: Position,
    ) -> Result<Spans, Fault> {
        let sampled = self.ordinary_actor_draws(view, enemies, content)?;
        sinks.display.receive(Spans::default(), || {
            Self::prepare_ordinary_sprites(
                room_video,
                samus,
                sampled,
                OrdinarySpriteEncoding {
                    sink: sinks.ridley_body,
                    sets: self.passage.room.owner_sets(content)?,
                },
            )
        })
    }

    fn prepare_ordinary_sprites(
        room_video: &mut RoomVideo,
        samus: Option<&[player::appearance::BodyDraw]>,
        sampled: Option<OrdinaryActorDraws>,
        encoding: OrdinarySpriteEncoding<'_>,
    ) -> Result<Spans, Fault> {
        if sampled.is_none() && samus.is_none() {
            return Ok(Spans::default());
        }
        room_video.prepare_ordinary_sprites(|batch| {
            Self::encode_ordinary_sprites(batch, samus, sampled.unwrap_or_default(), encoding)
        })
    }

    fn encode_ordinary_sprites(
        batch: &mut NmiBatch,
        samus: Option<&[player::appearance::BodyDraw]>,
        OrdinaryActorDraws { early, body, late }: OrdinaryActorDraws,
        OrdinarySpriteEncoding { sink, sets }: OrdinarySpriteEncoding<'_>,
    ) -> Result<Spans, Fault> {
        let early_door = write_all(batch, sets, &early)?;
        let visible = samus.map(|figure| append_body(batch, figure)).transpose()?;
        sink.write(batch, sets, &body).map_err(Fault::Sprites)?;
        let late_door = write_all(batch, sets, &late)?;
        Ok(Spans {
            samus: visible,
            door: late_door.or(early_door),
        })
    }
}

#[cfg(test)]
mod tests;
