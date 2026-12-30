use core::num::Wrapping;

use render::ColourOwner;
use render::budget::Placing;
use render::sprite::SpriteRequestIndex;
use render::sprite::{
    SpriteActorDepth, SpriteClip, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteLayer,
    SpriteSpan,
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
use crate::colour::PaletteOwners;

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
pub struct BodyDraw {
    pub requests: Vec<SpriteDrawRequest>,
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

#[derive(Clone, Copy)]
pub struct RidleyPictureContent<'a> {
    pub art: &'a RidleyArt,
    pub owners: PaletteOwners,
}

#[derive(Default)]
pub struct SideDraws {
    requests: Vec<SpriteDrawRequest>,
    attached_door: Option<SpriteRequestIndex>,
}

impl SideDraws {
    #[must_use]
    pub fn new(mut requests: Vec<SpriteDrawRequest>, door: Option<SpriteDrawRequest>) -> Self {
        let attached_door = door.as_ref().map(|_| SpriteRequestIndex(requests.len()));
        requests.extend(door);
        Self {
            requests,
            attached_door,
        }
    }

    #[must_use]
    pub fn requests(&self) -> &[SpriteDrawRequest] {
        &self.requests
    }

    #[must_use]
    pub fn into_requests(self) -> Vec<SpriteDrawRequest> {
        self.requests
    }

    #[must_use]
    pub fn is_attached_door(&self, request: SpriteRequestIndex) -> bool {
        self.attached_door == Some(request)
    }
}

impl HisPicture {
    #[must_use]
    pub fn early_draws(self, content: RidleyPictureContent<'_>, room: RoomAsDrawn) -> SideDraws {
        let draws = self.appendage_draws(content, room.view);
        if self.order.opportunity == RoomLayerOrder::Before {
            self.side_draws(content, room, draws)
        } else {
            SideDraws::new(draws, None)
        }
    }

    #[must_use]
    pub fn body_draw(
        self,
        content: RidleyPictureContent<'_>,
        BodyView { view, depth }: BodyView,
        shake: BodyShake,
    ) -> BodyDraw {
        let Some(body) = self.body else {
            return BodyDraw {
                requests: Vec::new(),
                frames_left: shake.frames_left,
            };
        };
        let ShakenBody { place, frames_left } = shake.at(on_screen(body.position, view));
        let colours = self.parts_palette(content.owners);
        let requests = content.art.bodies[body.look]
            .iter()
            .filter_map(|part| part_draw(part, place, colours, depth))
            .collect();
        BodyDraw {
            requests,
            frames_left,
        }
    }

    #[must_use]
    pub fn clocked_body_draw(
        self,
        content: RidleyPictureContent<'_>,
        view: BodyView,
        clock: &mut ActorClock,
    ) -> Option<BodyDraw> {
        let shake = BodyShake {
            frames_left: BodyShakeFrames::new(u8::try_from(clock.shake).ok()?)?,
            runs: clock.count,
        };
        let result = self.body_draw(content, view, shake);
        clock.hold_shake(u16::from(result.frames_left.get()));
        Some(result)
    }

    #[must_use]
    pub fn late_draws(self, content: RidleyPictureContent<'_>, room: RoomAsDrawn) -> SideDraws {
        if self.order.opportunity == RoomLayerOrder::After {
            self.side_draws(content, room, Vec::new())
        } else {
            SideDraws::default()
        }
    }

    fn parts_palette(&self, owners: PaletteOwners) -> SpriteColours {
        match self.parts.map(|parts| parts.colours) {
            Some(FightColours::Hurt) => SpriteColours::Owner(ColourOwner::Flashing),
            Some(FightColours::Normal) | None => {
                SpriteColours::Owner(ColourOwner::Actor(owners.ridley))
            }
        }
    }

    fn appendage_draws(
        self,
        content: RidleyPictureContent<'_>,
        view: Pair<Px>,
    ) -> Vec<SpriteDrawRequest> {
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
                colours: self.parts_palette(content.owners),
                ..clipped(
                    SpriteLayer::ActorsDuringTurns,
                    content.art.figure(look),
                    on_screen(position, view),
                )
            })
            .collect()
    }

    fn side_draws(
        self,
        content: RidleyPictureContent<'_>,
        room: RoomAsDrawn,
        mut draws: Vec<SpriteDrawRequest>,
    ) -> SideDraws {
        let layer = match self.order.opportunity {
            RoomLayerOrder::Before => SpriteLayer::ActorsDuringTurns,
            RoomLayerOrder::After => SpriteLayer::ActorsLast,
        };
        let view = room.view;
        let baby = self
            .baby
            .filter(|_| self.order.baby == BabyPicture::WithRidley)
            .map(|baby| baby_draw(layer, content.art, baby, view));
        let door = room
            .door
            .map(|position| door_draw(layer, content, position, room.shaking));
        draws.extend(baby);
        SideDraws::new(draws, door)
    }
}

fn baby_draw(
    layer: SpriteLayer,
    art: &RidleyArt,
    baby: Drawn<BabyLook>,
    view: Pair<Px>,
) -> SpriteDrawRequest {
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

fn clipped(layer: SpriteLayer, figure: &SpriteFigure, place: Pair<i16>) -> SpriteDrawRequest {
    SpriteDrawRequest {
        clip: SpriteClip::LeavesOut(SCREEN_ROWS),
        ..SpriteDrawRequest::unclipped(layer, figure.clone(), place, Placing::Wrapping)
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
) -> Option<SpriteDrawRequest> {
    let origin = part_origin(place, part.offset)?;
    Some(SpriteDrawRequest {
        colours,
        clip: SpriteClip::SinksCarryingColumn,
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::Actors(depth),
            part.figure.clone(),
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

fn door_draw(
    layer: SpriteLayer,
    content: RidleyPictureContent<'_>,
    position: Pair<Px>,
    shaking: u16,
) -> SpriteDrawRequest {
    let Wrapping(x) = shifted_pixel(position.x, door_shift(shaking));
    let Wrapping(lines) = position.y;
    let place = Pair {
        x: x.cast_signed(),
        y: (lines % DOOR_LINES).cast_signed(),
    };
    SpriteDrawRequest {
        colours: SpriteColours::Owner(ColourOwner::Actor(content.owners.his_door)),
        clip: SpriteClip::Parks,
        ..SpriteDrawRequest::unclipped(layer, content.art.door.clone(), place, Placing::Capped)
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
