//! Ridley's picture in his room (boss-ceres-ridley §23) through the clean model: his content as
//! the model's figures, what each group of his draws reads of the room, and each draw's pieces
//! written at the slots the sprite budget gives.

use core::ops::Range;

use boss_ceres_ridley::{
    ArtPiece, BabyLook, BodyPart, BodyShake, BodyShakeFrames, DoorBeside, HisPicture, LinkFigure,
    PictureDraw, PictureFigure, PiecePalette, PieceSize, PieceX, RidleyArt, RidleyLook, RoomActor,
    RoomAsDrawn, StationActors, TIP_LOOKS, WING_BEATS, WingFigures,
};
use data::assets::ridley_picture::Art;
use data::spritemap::{ExtendedMap, SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};
use enum_map::EnumMap;
use types::{Pair, Parts as _, Position, Px};

use super::{Content, Fault, State, station::Enemies};
use crate::intent::{self, SpriteDraw, SpritePiece};
use crate::state::video::NmiBatch;

/// A piece's look as the model passes it through: its attributes, the palette apart.
type Look = SpriteAttributes;

/// A figure's pieces in the model's terms.
type Figure = Vec<ArtPiece<Look>>;

/// A body figure's parts in the model's terms, each with its offset.
type Body = Vec<(Pair<i16>, Figure)>;

/// His content in the model's terms, each piece checked.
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
    /// The imported art as the model's figures: the links listed from the base, the baby's
    /// looks in their order and the body seen from the left.
    ///
    /// The writer ORs a draw's palette into each piece of the tail, the wings, the body and
    /// the door, which the model's palette replaces, so each of those pieces has palette 0.
    fn new(art: &Art) -> Result<Self, Fault> {
        let parts = |map: &Spritemap| figure(map, false);
        let body = |maps: &Vec<ExtendedMap>| {
            maps.iter()
                .map(|map| {
                    let pieces = map
                        .pieces
                        .iter()
                        .map(|piece| self::piece(&piece.sprite, piece.x_word, false))
                        .collect::<Result<_, _>>()?;
                    Ok((map.offset, pieces))
                })
                .collect::<Result<Body, Fault>>()
        };
        let [base, middle, outer] = &art.links;
        let [first, second, third] = &art.baby;
        let [left, right] = &art.wings;
        let looks = &art.left;
        let (base, middle, outer) = (parts(base)?, parts(middle)?, parts(outer)?);
        let (first, second, third) = (
            figure(first, true)?,
            figure(second, true)?,
            figure(third, true)?,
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

    /// The model's content, borrowed from these figures.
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

/// Each of `items` through `convert`, in order, or the first fault.
fn try_map<T, U, const N: usize>(
    items: &[T; N],
    convert: impl Fn(&T) -> Result<U, Fault>,
) -> Result<[U; N], Fault> {
    let converted = items.iter().map(convert).collect::<Result<Vec<_>, _>>()?;
    converted.try_into().map_err(|_| Fault::RidleyPicture)
}

/// A map's pieces in order; `own` keeps each piece's palette, which only the baby's draw reads.
fn figure(map: &Spritemap, own: bool) -> Result<Figure, Fault> {
    map.entries
        .iter()
        .map(|entry| piece(entry, entry.x.cast_unsigned(), own))
        .collect()
}

/// One content piece, its x as the stored word's offset bits: its low byte and the next bit.
fn piece(entry: &SpritemapEntry, x_word: u16, own: bool) -> Result<ArtPiece<Look>, Fault> {
    let [low, high] = x_word.to_le_bytes();
    let x = PieceX::new(u16::from_le_bytes([low, high & 1]))
        .filter(|x| x.offset() == entry.x)
        .ok_or(Fault::RidleyPicture)?;
    let palette = PiecePalette::new(entry.attributes.palette)
        .filter(|palette| own || palette.number() == 0)
        .ok_or(Fault::RidleyPicture)?;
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

/// The actor right after him, when it is a door, with whether it is drawn with him.
fn door_beside(actors: &StationActors) -> Option<DoorBeside> {
    match actors.rest.first()? {
        RoomActor::Door(door) => Some(DoorBeside {
            position: door.position,
            drawn_with_him: door.phase.drawn_with_ridley(),
        }),
        RoomActor::Vent => None,
    }
}

/// The room's camera in whole pixels.
fn pixels(view: Position) -> Pair<Px> {
    Pair {
        x: view.x.pixel(),
        y: view.y.pixel(),
    }
}

/// A draw's pieces written at the slots the sprite budget gives; the slots it took.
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
    let start = usize::from(batch.sprites.0.0);
    batch
        .draw_sprites(draw.placing, &SpriteDraw { pieces })
        .map_err(Fault::Sprites)?;
    Ok(start..usize::from(batch.sprites.0.0))
}

/// Each draw written in order; the slots the door's took, if it was drawn.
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

impl State {
    /// The room's sprites in Ridley's room: his early draws, Samus's picture, his body and his
    /// late draws (`PictureOrder`). His body's draw spends his own shake's clock (the enemy
    /// framework's, which counted his turn).
    pub(super) fn write_ordinary_sprites(
        &mut self,
        samus: Option<&super::samus_picture::BodyDraws>,
        enemies: &mut Enemies,
        view: Position,
        content: &Content,
    ) -> Result<Spans, Fault> {
        let (Some(art), Some(run), Some(clock)) = (
            content.ridley_picture.as_ref(),
            enemies.ridley,
            enemies.ridley_clock.as_mut(),
        ) else {
            return Ok(Spans {
                samus: samus
                    .map(|body| self.write_ordinary_fight_body(body))
                    .transpose()?,
                door: None,
            });
        };
        let figures = Figures::new(art)?;
        let after = enemies.actors.as_ref().and_then(door_beside);
        let drawing = run.ridley.drawing();
        let picture = HisPicture {
            parts: run.parts,
            order: run
                .ridley
                .picture_order(after.is_some_and(|door| door.drawn_with_him)),
            body: drawing.ridley,
            baby: drawing.baby,
        };
        let early = RoomAsDrawn {
            view: self.vent_camera(),
            door: door_beside(&self.station.actors),
            shaking: self.quake.0.remaining().0,
        };
        let late = RoomAsDrawn {
            view: pixels(view),
            door: after,
            shaking: enemies.quake.remaining().0,
        };
        let shake = BodyShake {
            frames_left: u8::try_from(clock.shake)
                .ok()
                .and_then(BodyShakeFrames::new)
                .ok_or(Fault::RidleyPicture)?,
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

        self.room_video.begin_ordinary_sprites();
        let early_door = write_all(&mut self.room_video.video.batch, &early)?;
        let samus = samus
            .map(|body| self.room_video.append_ordinary_body(body))
            .transpose()?;
        let batch = &mut self.room_video.video.batch;
        if let Some(draw) = &body.draw {
            write(batch, draw)?;
        }
        let late_door = write_all(batch, &late)?;
        Ok(Spans {
            samus,
            door: late_door.or(early_door),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Figures;
    use crate::intent::SpriteDraw;
    use crate::production::played::station::Enemies;
    use crate::production::played::tests::{content, state};
    use boss_ceres_ridley::{BabyLook, HisPicture, RoomAsDrawn};
    use core::num::Wrapping;
    use data::assets::ridley_picture::{Art, BodyLooks};
    use data::spritemap::{
        ExtendedMap, ExtendedPiece, SpriteAttributes, Spritemap, SpritemapEntry,
    };
    use types::Pair;

    fn piece(tile: u16, palette: u8) -> SpritemapEntry {
        SpritemapEntry {
            attributes: SpriteAttributes {
                tile,
                palette,
                ..SpriteAttributes::default()
            },
            ..SpritemapEntry::default()
        }
    }

    fn map(tile: u16, palette: u8) -> Spritemap {
        Spritemap {
            entries: vec![piece(tile, palette)],
        }
    }

    fn art(door_palette: u8) -> Art {
        let body = BodyLooks {
            rest: vec![ExtendedMap {
                offset: Pair { x: 0, y: 0 },
                pieces: vec![ExtendedPiece {
                    sprite: piece(2, 0),
                    x_word: 0,
                }],
            }],
            open: Vec::new(),
            wide: Vec::new(),
            takeoff1: Vec::new(),
            takeoff2: Vec::new(),
        };
        Art {
            baby: [map(1, 3), Spritemap::default(), Spritemap::default()],
            wings: core::array::from_fn(|_| core::array::from_fn(|_| Spritemap::default())),
            links: core::array::from_fn(|_| Spritemap::default()),
            tip: core::array::from_fn(|_| Spritemap::default()),
            left: body.clone(),
            right: body,
            front: Vec::new(),
            attached_door: map(3, door_palette),
        }
    }

    #[test]
    fn the_content_keeps_the_babys_palette_and_refuses_one_the_writer_would_or_in() {
        let figures = Figures::new(&art(0)).unwrap();
        let first = &figures.babies[BabyLook::First];
        assert_eq!(first.first().map(|piece| piece.palette.number()), Some(3));
        assert!(Figures::new(&art(2)).is_err());
    }

    #[test]
    fn without_ridley_only_her_picture_is_written() {
        let mut room = state(Vec::new());
        let mut lone = SpriteDraw::default();
        lone.lone(Pair { x: 0, y: 0 }, SpriteAttributes::default());
        let samus = crate::production::played::samus_picture::BodyDraws(vec![(
            types::sprite_budget::Placing::Lone,
            lone,
        )]);
        let mut enemies = Enemies::none(room.quake.0);
        let spans = room
            .write_ordinary_sprites(
                Some(&samus),
                &mut enemies,
                room.camera.0.position(),
                &content(),
            )
            .unwrap();
        assert_eq!(spans.samus, Some(0..1));
        assert_eq!(spans.door, None);
        // The model draws nothing for a picture with no parts, look or baby.
        let figures = Figures::new(&art(0)).unwrap();
        let room = RoomAsDrawn {
            view: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            door: None,
            shaking: 0,
        };
        let picture = HisPicture {
            parts: None,
            order: boss_ceres_ridley::FightPictureStage::Fighting.order(false),
            body: None,
            baby: Some(boss_ceres_ridley::Drawn {
                look: BabyLook::First,
                position: Pair {
                    x: Wrapping(0),
                    y: Wrapping(0),
                },
            }),
        };
        let draws = figures.with_art(|art| picture.late_draws(art, room));
        assert_eq!(draws.len(), 1);
    }
}
