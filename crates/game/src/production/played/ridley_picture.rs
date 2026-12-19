use crate::production::played::room_video::RoomVideo;
use crate::production::played::station::ActorFault;
use core::ops::Range;

use actors::bosses::ridley::art::{
    ArtPiece, BodyPart, LinkFigure, PictureFigure, PiecePalette, PieceSize, PieceX, RidleyArt,
    TIP_LOOKS, WING_BEATS, WingFigures,
};
use actors::bosses::ridley::baby::BabyLook;
use actors::bosses::ridley::picture::{
    BodyShake, BodyShakeFrames, HisPicture, PictureDraw, RoomAsDrawn,
};
use actors::bosses::ridley::roar::RidleyLook;
use actors::population::roster::{RoomActor, StationActors};
use data::assets::ridley_picture::Art;
use data::spritemap::{ExtendedMap, SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
use enum_map::EnumMap;
use types::{Pair, Parts as _, Position, Px};

use super::{Content, Fault, State, station::Enemies};

use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::video::NmiBatch;

type Look = SpriteAttributes;

type Figure = Vec<ArtPiece<Look>>;

type Body = Vec<(Pair<i16>, Figure)>;

struct Figures {
    tips: [Figure; TIP_LOOKS],
    links: EnumMap<LinkFigure, Figure>,
    left_wings: [Figure; WING_BEATS],
    right_wings: [Figure; WING_BEATS],
    babies: EnumMap<BabyLook, Figure>,
    door: Figure,
    bodies: EnumMap<RidleyLook, Body>,
}

impl Figures {
    fn new(art: &Art) -> Result<Self, Fault> {
        let parts = |map: &Spritemap| figure(map, PaletteSource::Actor);
        let [base, middle, outer] = &art.links;
        let [first, second, third] = &art.baby;
        let [left, right] = &art.wings;
        let looks = &art.left;
        let (base, middle, outer) = (parts(base)?, parts(middle)?, parts(outer)?);
        let (first, second, third) = (
            figure(first, PaletteSource::Piece)?,
            figure(second, PaletteSource::Piece)?,
            figure(third, PaletteSource::Piece)?,
        );
        let (rest, open, wide, takeoff1, takeoff2) = (
            body(&looks.rest)?,
            body(&looks.open)?,
            body(&looks.wide)?,
            body(&looks.takeoff1)?,
            body(&looks.takeoff2)?,
        );
        Ok(Self {
            tips: try_map(&art.tip, parts)?,
            links: enum_map::enum_map! {
                LinkFigure::Base => base.clone(),
                LinkFigure::Middle => middle.clone(),
                LinkFigure::Outer => outer.clone(),
            },
            left_wings: try_map(left, parts)?,
            right_wings: try_map(right, parts)?,
            babies: enum_map::enum_map! {
                BabyLook::First => first.clone(),
                BabyLook::Second => second.clone(),
                BabyLook::Third => third.clone(),
            },
            door: parts(&art.attached_door)?,
            bodies: enum_map::enum_map! {
                RidleyLook::Rest => rest.clone(),
                RidleyLook::Open => open.clone(),
                RidleyLook::Wide => wide.clone(),
                RidleyLook::TakeOff1 => takeoff1.clone(),
                RidleyLook::TakeOff2 => takeoff2.clone(),
            },
        })
    }

    fn with_art<R>(&self, f: impl FnOnce(&RidleyArt<'_, Look>) -> R) -> R {
        let parts: EnumMap<RidleyLook, Vec<_>> = EnumMap::from_fn(|look| {
            self.bodies[look]
                .iter()
                .map(|(offset, pieces)| BodyPart {
                    offset: *offset,
                    pieces,
                })
                .collect::<Vec<_>>()
        });
        f(&RidleyArt {
            tips: self.tips.each_ref().map(Vec::as_slice),
            links: EnumMap::from_fn(|link| self.links[link].as_slice()),
            wings: WingFigures {
                left: self.left_wings.each_ref().map(Vec::as_slice),
                right: self.right_wings.each_ref().map(Vec::as_slice),
            },
            babies: EnumMap::from_fn(|look| self.babies[look].as_slice()),
            door: &self.door,
            bodies: EnumMap::from_fn(|look| parts[look].as_slice()),
        })
    }
}

fn try_map<T, U, const N: usize>(
    items: &[T; N],
    convert: impl Fn(&T) -> Result<U, Fault>,
) -> Result<[U; N], Fault> {
    let converted = items.iter().map(convert).collect::<Result<Vec<_>, _>>()?;
    converted
        .try_into()
        .map_err(|_| Fault::Actor(ActorFault::RIDLEY_PICTURE))
}

#[derive(Clone, Copy)]
enum PaletteSource {
    Actor,
    Piece,
}

impl PaletteSource {
    const fn keeps(self, palette: PiecePalette) -> bool {
        matches!(self, Self::Piece) || palette.comes_from_actor()
    }
}

fn body(maps: &[ExtendedMap]) -> Result<Body, Fault> {
    maps.iter()
        .map(|map| {
            let pieces = map
                .pieces
                .iter()
                .map(|piece| self::piece(&piece.sprite, piece.x_word, PaletteSource::Actor))
                .collect::<Result<_, _>>()?;
            Ok((map.offset, pieces))
        })
        .collect()
}

fn figure(map: &Spritemap, source: PaletteSource) -> Result<Figure, Fault> {
    map.entries
        .iter()
        .map(|entry| piece(entry, entry.x.cast_unsigned(), source))
        .collect()
}

fn piece(
    entry: &SpritemapEntry,
    x_word: u16,
    source: PaletteSource,
) -> Result<ArtPiece<Look>, Fault> {
    let [low, high] = x_word.to_le_bytes();
    let x = PieceX::new(u16::from_le_bytes([low, high & 1]))
        .filter(|x| x.offset() == entry.x)
        .ok_or(Fault::Actor(ActorFault::RIDLEY_PICTURE))?;
    let palette = PiecePalette::new(entry.attributes.palette)
        .filter(|palette| source.keeps(*palette))
        .ok_or(Fault::Actor(ActorFault::RIDLEY_PICTURE))?;
    Ok(ArtPiece {
        x,
        y: entry.y.cast_signed(),
        size: match entry.size {
            SpriteSize::Small => PieceSize::Small,
            SpriteSize::Large => PieceSize::Large,
        },
        look: SpriteAttributes {
            palette: 0,
            ..entry.attributes
        },
        palette,
    })
}

fn door_beside(actors: &StationActors) -> Option<Pair<Px>> {
    match actors.room_actors().next()? {
        RoomActor::Door(door) => door.position_beside_ridley(),
        RoomActor::Vent(_) | RoomActor::MountedVent(_) => None,
    }
}

fn pixels(view: Position) -> Pair<Px> {
    Pair {
        x: view.x.pixel(),
        y: view.y.pixel(),
    }
}

fn write(batch: &mut NmiBatch, draw: &PictureDraw<Look>) -> Result<Range<usize>, Fault> {
    let pieces = draw
        .pieces
        .iter()
        .map(|piece| SpritePiece {
            at: Pair {
                x: i32::from(piece.place.x),
                y: i32::from(piece.place.y),
            },
            look: SpriteAttributes {
                palette: piece.palette.number(),
                ..piece.look
            },
            placing: intent::Placing::Mapped(match piece.size {
                PieceSize::Small => SpriteSize::Small,
                PieceSize::Large => SpriteSize::Large,
            }),
        })
        .collect();
    let start = usize::from(batch.sprites.0);
    batch
        .draw_sprites(draw.placing, &SpriteDraw { pieces })
        .map_err(Fault::Sprites)?;
    Ok(start..usize::from(batch.sprites.0))
}

fn write_all(
    batch: &mut NmiBatch,
    draws: &[PictureDraw<Look>],
) -> Result<Option<Range<usize>>, Fault> {
    let mut door = None;
    for draw in draws {
        let slots = write(batch, draw)?;
        if draw.figure == PictureFigure::Door {
            door = Some(slots);
        }
    }
    Ok(door)
}

pub(super) struct Spans {
    pub(super) samus: Option<Range<usize>>,
    pub(super) door: Option<Range<usize>>,
}

struct OrdinaryActorDraws {
    early: Vec<PictureDraw<Look>>,
    body: Option<PictureDraw<Look>>,
    late: Vec<PictureDraw<Look>>,
}

impl State {
    fn ordinary_actor_draws(
        &self,
        view: Position,
        (enemies, content): (&mut Enemies, &Content),
    ) -> Result<Option<OrdinaryActorDraws>, Fault> {
        let (Some(art), Some(run)) = (content.ridley_picture.as_ref(), enemies.ridley.as_ref())
        else {
            return Ok(None);
        };
        let figures = Figures::new(art)?;
        let after = enemies.actors.as_ref().and_then(door_beside);
        let drawing = run.ridley.drawing();
        let picture = HisPicture {
            parts: run.parts,
            order: run.ridley.picture_order(),
            body: drawing.ridley,
            baby: drawing.baby,
        };
        let early = RoomAsDrawn {
            view: self.vent_camera(),
            door: door_beside(&self.station.actors),
            shaking: self.quake.remaining().0,
        };
        let late = RoomAsDrawn {
            view: pixels(view),
            door: after,
            shaking: enemies.quake.remaining().0,
        };
        let clock = &mut enemies
            .actors
            .as_mut()
            .and_then(StationActors::ridley_mut)
            .ok_or(Fault::Actor(ActorFault::STATION_STATE))?
            .clock;
        let shake = BodyShake {
            frames_left: u8::try_from(clock.shake)
                .ok()
                .and_then(BodyShakeFrames::new)
                .ok_or(Fault::Actor(ActorFault::RIDLEY_PICTURE))?,
            runs: clock.count,
        };
        let (early, body, late) = figures.with_art(|art| {
            (
                picture.early_draws(art, early),
                picture.body_draw(art, late.view, shake),
                picture.late_draws(art, late),
            )
        });
        clock.shake = u16::from(body.frames_left.get());

        Ok(Some(OrdinaryActorDraws {
            early,
            body: body.draw,
            late,
        }))
    }

    pub(super) fn write_ordinary_sprites(
        &self,
        room_video: &mut RoomVideo,
        (samus, view): (Option<&super::samus_picture::BodyDraws>, Position),
        (enemies, content, sinks): (&mut Enemies, &Content, super::PictureSinks),
    ) -> Result<Spans, Fault> {
        let sampled = self.ordinary_actor_draws(view, (enemies, content))?;
        sinks.display.receive(
            Spans {
                samus: None,
                door: None,
            },
            || Self::encode_ordinary_sprites(room_video, samus, sampled, sinks.ridley_body),
        )
    }

    fn encode_ordinary_sprites(
        room_video: &mut RoomVideo,
        samus: Option<&super::samus_picture::BodyDraws>,
        sampled: Option<OrdinaryActorDraws>,
        sink: super::RidleyBodySink,
    ) -> Result<Spans, Fault> {
        let Some(OrdinaryActorDraws { early, body, late }) = sampled else {
            return Ok(Spans {
                samus: samus
                    .map(|body| Self::write_ordinary_fight_body(room_video, body))
                    .transpose()?,
                door: None,
            });
        };
        room_video.begin_ordinary_sprites();
        let early_door = write_all(&mut room_video.video.batch, &early)?;
        let samus = samus
            .map(|body| room_video.append_ordinary_body(body))
            .transpose()?;
        let batch = &mut room_video.video.batch;
        sink.write(body.as_ref(), |draw| write(batch, draw).map(drop))?;
        let late_door = write_all(batch, &late)?;
        Ok(Spans {
            samus,
            door: late_door.or(early_door),
        })
    }
}

#[cfg(test)]
mod tests;
