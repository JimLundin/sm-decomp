use core::num::Wrapping;

use render::budget::Placing;
use render::sprite::SpriteRequestIndex;
use render::sprite::{
    SpriteActorDepth, SpriteClip, SpriteColourRow, SpriteColours, SpriteDrawRequest, SpriteFigure,
    SpriteLayer, SpriteSpan,
};
use types::bounded::{Bounded, add_words};
use types::bounded_quantity;
use types::{Pair, Px, shifted_pixel};

use crate::bosses::ridley::Drawn;
use crate::bosses::ridley::art::{BodyPart, LinkFigure, PictureFigure, RidleyArt};
use crate::bosses::ridley::baby::BabyLook;
use crate::bosses::ridley::fight::picture::{
    BabyPicture, FightColours, FightParts, FightPictureOrder, RoomLayerOrder,
};
use crate::bosses::ridley::roar::RidleyLook;
use crate::bosses::ridley::tail::flight::TAIL_SEGMENTS;
use crate::clock::{ActorClock, shake_offset};

const fn tail_figures(tip: super::fight::picture::TailTipLook) -> [PictureFigure; TAIL_SEGMENTS] {
    [
        PictureFigure::Tip(tip),
        PictureFigure::Link(LinkFigure::Outer),
        PictureFigure::Link(LinkFigure::Outer),
        PictureFigure::Link(LinkFigure::Middle),
        PictureFigure::Link(LinkFigure::Middle),
        PictureFigure::Link(LinkFigure::Base),
        PictureFigure::Link(LinkFigure::Base),
    ]
}

const FIRST_SCREEN_ROW: i16 = 0;
const LAST_SCREEN_ROW: i16 = 223;
const SCREEN_ROWS: SpriteSpan =
    SpriteSpan::new(FIRST_SCREEN_ROW, LAST_SCREEN_ROW).expect("ordered screen rows");
const PARTS_WINDOW: core::ops::RangeInclusive<i32> = -128..=383;
const MOST_SHAKE_FRAMES: u16 = 64;
const DOORS_COLOUR_ROW: u16 = 7;
const DOOR_COLOUR_ROW: u16 = 2;
const NORMAL_COLOURS: SpriteColours =
    SpriteColours::Replaced(SpriteColourRow::of::<DOORS_COLOUR_ROW>());
const HURT_COLOURS: SpriteColours = SpriteColours::Replaced(SpriteColourRow::FIRST);
const DOOR_COLOURS: SpriteColours =
    SpriteColours::Replaced(SpriteColourRow::of::<DOOR_COLOUR_ROW>());

const DOOR_LINES: u16 = 256;
const DOOR_SHAKE_FRAMES: u16 = 4;
const FAR_SHIFT_FRAME: u16 = 2;
const NEAR_SHIFT_FRAME: u16 = 3;
const FAR_SHIFT: i16 = -4;
const NEAR_SHIFT: i16 = -1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomAsDrawn {
    pub view: Pair<Px>,
    pub door: Option<Pair<Px>>,
    pub shaking: u16,
}

bounded_quantity! {
    pub struct BodyShakeFrames(Bounded<u8, 0, MOST_SHAKE_FRAMES>) as u8;
}

impl BodyShakeFrames {
    pub const NONE: Self = Self(Bounded::LOWEST);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyShake {
    pub frames_left: BodyShakeFrames,
    pub runs: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyDraw<'figure> {
    pub requests: Vec<SpriteDrawRequest<'figure>>,
    pub frames_left: BodyShakeFrames,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyView {
    pub view: Pair<Px>,
    pub depth: SpriteActorDepth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HisPicture {
    pub parts: Option<FightParts>,
    pub order: FightPictureOrder,
    pub body: Option<Drawn<RidleyLook>>,
    pub baby: Option<Drawn<BabyLook>>,
}

#[derive(Default)]
pub struct SideDraws<'figure> {
    requests: Vec<SpriteDrawRequest<'figure>>,
    attached_door: Option<SpriteRequestIndex>,
}

impl<'figure> SideDraws<'figure> {
    #[must_use]
    pub fn new(
        mut requests: Vec<SpriteDrawRequest<'figure>>,
        door: Option<SpriteDrawRequest<'figure>>,
    ) -> Self {
        let attached_door = door.map(|_| SpriteRequestIndex(requests.len()));
        requests.extend(door);
        Self {
            requests,
            attached_door,
        }
    }

    #[must_use]
    pub fn requests(&self) -> &[SpriteDrawRequest<'figure>] {
        &self.requests
    }

    #[must_use]
    pub fn into_requests(self) -> Vec<SpriteDrawRequest<'figure>> {
        self.requests
    }

    #[must_use]
    pub fn is_attached_door(&self, request: SpriteRequestIndex) -> bool {
        self.attached_door == Some(request)
    }
}

impl HisPicture {
    #[must_use]
    pub fn early_draws(self, art: &RidleyArt, room: RoomAsDrawn) -> SideDraws<'_> {
        let draws = self.appendage_draws(art, room.view);
        if self.order.opportunity == RoomLayerOrder::Before {
            self.side_draws(art, room, draws)
        } else {
            SideDraws::new(draws, None)
        }
    }

    #[must_use]
    pub fn body_draw(
        self,
        art: &RidleyArt,
        BodyView { view, depth }: BodyView,
        shake: BodyShake,
    ) -> BodyDraw<'_> {
        let Some(body) = self.body else {
            return BodyDraw {
                requests: Vec::new(),
                frames_left: shake.frames_left,
            };
        };
        let ShakenBody { place, frames_left } = shake.at(on_screen(body.position, view));
        let colours = self.parts_palette();
        let requests = art.bodies[body.look]
            .iter()
            .filter_map(|part| part_draw(part, place, colours, depth))
            .collect();
        BodyDraw {
            requests,
            frames_left,
        }
    }

    #[must_use]
    pub fn clocked_body_draw<'figure>(
        self,
        art: &'figure RidleyArt,
        view: BodyView,
        clock: &mut ActorClock,
    ) -> Option<BodyDraw<'figure>> {
        let shake = BodyShake {
            frames_left: BodyShakeFrames::new(u8::try_from(clock.shake).ok()?)?,
            runs: clock.count,
        };
        let result = self.body_draw(art, view, shake);
        clock.hold_shake(u16::from(result.frames_left.get()));
        Some(result)
    }

    #[must_use]
    pub fn late_draws(self, art: &RidleyArt, room: RoomAsDrawn) -> SideDraws<'_> {
        if self.order.opportunity == RoomLayerOrder::After {
            self.side_draws(art, room, Vec::new())
        } else {
            SideDraws::default()
        }
    }

    fn parts_palette(&self) -> SpriteColours {
        match self.parts.map(|parts| parts.colours) {
            Some(FightColours::Hurt) => HURT_COLOURS,
            Some(FightColours::Normal) | None => NORMAL_COLOURS,
        }
    }

    fn appendage_draws(self, art: &RidleyArt, view: Pair<Px>) -> Vec<SpriteDrawRequest<'_>> {
        let Some(parts) = self.parts else {
            return Vec::new();
        };
        let tail = parts
            .tail
            .into_iter()
            .flat_map(|tail| tail_figures(tail.tip).into_iter().zip(tail.anchors))
            .map(|(look, position)| Drawn { look, position });
        let wings = parts.wing.map(|wing| Drawn {
            look: PictureFigure::Wings {
                facing: wing.facing,
                beat: wing.beat,
            },
            position: wing.anchor,
        });
        tail.chain(wings)
            .map(|Drawn { look, position }| SpriteDrawRequest {
                colours: self.parts_palette(),
                ..clipped(
                    SpriteLayer::ActorsDuringTurns,
                    art.figure(look),
                    on_screen(position, view),
                )
            })
            .collect()
    }

    fn side_draws<'figure>(
        self,
        art: &'figure RidleyArt,
        room: RoomAsDrawn,
        mut draws: Vec<SpriteDrawRequest<'figure>>,
    ) -> SideDraws<'figure> {
        let layer = match self.order.opportunity {
            RoomLayerOrder::Before => SpriteLayer::ActorsDuringTurns,
            RoomLayerOrder::After => SpriteLayer::ActorsLast,
        };
        let view = room.view;
        let baby = self
            .baby
            .filter(|_| self.order.baby == BabyPicture::WithRidley)
            .map(|baby| baby_draw(layer, art, baby, view));
        let door = room
            .door
            .map(|position| door_draw(layer, &art.door, position, room.shaking));
        draws.extend(baby);
        SideDraws::new(draws, door)
    }
}

fn baby_draw(
    layer: SpriteLayer,
    art: &RidleyArt,
    baby: Drawn<BabyLook>,
    view: Pair<Px>,
) -> SpriteDrawRequest<'_> {
    clipped(
        layer,
        &art.babies[baby.look],
        on_screen(baby.position, view),
    )
}

const fn on_screen(position: Pair<Px>, view: Pair<Px>) -> Pair<i16> {
    Pair {
        x: types::pixel_displacement(position.x, view.x),
        y: types::pixel_displacement(position.y, view.y),
    }
}

const fn clipped(
    layer: SpriteLayer,
    figure: &SpriteFigure,
    place: Pair<i16>,
) -> SpriteDrawRequest<'_> {
    SpriteDrawRequest {
        clip: SpriteClip::LeavesOut(SCREEN_ROWS),
        ..SpriteDrawRequest::unclipped(layer, figure, place, Placing::Wrapping)
    }
}

struct ShakenBody {
    place: Pair<i16>,
    frames_left: BodyShakeFrames,
}

impl BodyShake {
    const fn at(self, place: Pair<i16>) -> ShakenBody {
        let BodyShakeFrames(frames) = self.frames_left;
        match frames.predecessor() {
            Some(left) => ShakenBody {
                place: Pair {
                    x: add_words(
                        place.x.cast_unsigned(),
                        shake_offset(self.runs).cast_unsigned(),
                    )
                    .value
                    .get()
                    .cast_signed(),
                    y: place.y,
                },
                frames_left: BodyShakeFrames(left),
            },
            None => ShakenBody {
                place,
                frames_left: self.frames_left,
            },
        }
    }
}

fn part_draw(
    part: &BodyPart,
    place: Pair<i16>,
    colours: SpriteColours,
    depth: SpriteActorDepth,
) -> Option<SpriteDrawRequest<'_>> {
    let origin = part_origin(place, part.offset)?;
    Some(SpriteDrawRequest {
        colours,
        clip: SpriteClip::SinksCarryingColumn,
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::Actors(depth),
            &part.figure,
            origin,
            Placing::Wrapping,
        )
    })
}

fn part_origin(body: Pair<i16>, offset: Pair<i16>) -> Option<Pair<i16>> {
    fn admitted(body: i16, offset: i16) -> Option<i16> {
        let sum = add_words(body.cast_unsigned(), offset.cast_unsigned());
        let origin = sum.value.get().cast_signed();
        let tested = i32::from(origin).strict_add(i32::from(sum.carry.bit()));
        if PARTS_WINDOW.contains(&tested) {
            Some(origin)
        } else {
            None
        }
    }
    Some(Pair {
        x: admitted(body.x, offset.x)?,
        y: admitted(body.y, offset.y)?,
    })
}

const fn door_draw(
    layer: SpriteLayer,
    door: &SpriteFigure,
    position: Pair<Px>,
    shaking: u16,
) -> SpriteDrawRequest<'_> {
    let Wrapping(x) = shifted_pixel(position.x, door_shift(shaking));
    let Wrapping(lines) = position.y;
    let place = Pair {
        x: x.cast_signed(),
        y: (lines % DOOR_LINES).cast_signed(),
    };
    SpriteDrawRequest {
        colours: DOOR_COLOURS,
        clip: SpriteClip::Parks,
        ..SpriteDrawRequest::unclipped(layer, door, place, Placing::Capped)
    }
}

const fn door_shift(shaking: u16) -> i16 {
    match shaking % DOOR_SHAKE_FRAMES {
        FAR_SHIFT_FRAME => FAR_SHIFT,
        NEAR_SHIFT_FRAME => NEAR_SHIFT,
        _ => 0,
    }
}

#[cfg(test)]
mod tests;
