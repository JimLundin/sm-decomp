use core::num;

use enum_map::{Enum, EnumMap, enum_map};
use serde::{Deserialize, Serialize};
use types::bounded::subtract_words;
use types::{Pair, Px, Side};

pub type RoomPoint = Pair<Px>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DustArrival {
    None,
    DryTouchdown,
    WallJump {
        facing: Side,
        centre: RoomPoint,
        half_height: u16,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum DustLook {
    First,
    Second,
    Third,
    Fourth,
}

impl DustLook {
    const fn next(self) -> Option<Self> {
        match self {
            Self::First => Some(Self::Second),
            Self::Second => Some(Self::Third),
            Self::Third => Some(Self::Fourth),
            Self::Fourth => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DustClip(pub EnumMap<DustLook, num::NonZeroU16>);

const FIRST_VISITS: u16 = 2;
const SECOND_VISITS: u16 = 3;
const THIRD_VISITS: u16 = 4;
const FOURTH_VISITS: u16 = 5;

impl DustClip {
    fn visits(self, look: DustLook) -> num::NonZeroU16 {
        self.0[look]
    }

    #[must_use]
    pub fn reference() -> Self {
        const FIRST: num::NonZeroU16 = num::NonZeroU16::new(FIRST_VISITS).unwrap();
        const SECOND: num::NonZeroU16 = num::NonZeroU16::new(SECOND_VISITS).unwrap();
        const THIRD: num::NonZeroU16 = num::NonZeroU16::new(THIRD_VISITS).unwrap();
        const FOURTH: num::NonZeroU16 = num::NonZeroU16::new(FOURTH_VISITS).unwrap();
        Self(enum_map! {
            DustLook::First => FIRST,
            DustLook::Second => SECOND,
            DustLook::Third => THIRD,
            DustLook::Fourth => FOURTH,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dust {
    pub centre: RoomPoint,
    pub look: DustLook,
    pub visits_left: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DustPlacement {
    None,
    HorizontalOnly { left: u8 },
    SmallSprite { left: u8, top: u8, look: DustLook },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DustDrawing {
    Skipped,
    Fresh {
        arrival: DustArrival,
        view: RoomPoint,
        clip: DustClip,
    },
}

pub(crate) struct DustDraw {
    pub(crate) dust: Option<Dust>,
    pub(crate) placement: DustPlacement,
}

impl DustDrawing {
    pub(crate) fn prepare(self, before: Option<Dust>) -> DustDraw {
        let Self::Fresh {
            arrival,
            view,
            clip,
        } = self
        else {
            return DustDraw {
                dust: before,
                placement: DustPlacement::None,
            };
        };
        let Some(dust) = Dust::visit(before, arrival, clip) else {
            return DustDraw {
                dust: None,
                placement: DustPlacement::None,
            };
        };
        DustDraw {
            dust: Some(dust),
            placement: dust.placement(view),
        }
    }
}

const WALL_OFFSET: Px = num::Wrapping(6);
const ABOVE_FEET: Px = num::Wrapping(1);
const RISE: Px = num::Wrapping(1);
const HALF_SPRITE: u16 = 4;

fn sprite_corner(
    num::Wrapping(centre): Px,
    num::Wrapping(view): Px,
) -> Result<u8, num::TryFromIntError> {
    u8::try_from(subtract_words(subtract_words(centre, view), HALF_SPRITE))
}

impl Dust {
    fn spawn(centre: RoomPoint, facing: Side, half_height: u16, clip: DustClip) -> Self {
        let offset = match facing {
            Side::Left => WALL_OFFSET,
            Side::Right => -WALL_OFFSET,
        };
        Self {
            centre: RoomPoint {
                x: centre.x + offset,
                y: centre.y + (num::Wrapping(half_height) - ABOVE_FEET),
            },
            look: DustLook::First,
            visits_left: clip.visits(DustLook::First),
        }
    }

    fn spend_visit(self, clip: DustClip) -> Option<Self> {
        let next = match num::NonZeroU16::new(self.visits_left.get() - 1) {
            Some(visits_left) => Self {
                visits_left,
                ..self
            },
            None => {
                let look = self.look.next()?;
                Self {
                    look,
                    visits_left: clip.visits(look),
                    ..self
                }
            }
        };
        Some(next)
    }

    pub(crate) fn visit(
        before: Option<Self>,
        arrival: DustArrival,
        clip: DustClip,
    ) -> Option<Self> {
        let dust = match arrival {
            DustArrival::None => before.and_then(|dust| dust.spend_visit(clip)),
            DustArrival::DryTouchdown => None,
            DustArrival::WallJump {
                facing,
                centre,
                half_height,
            } => Some(Self::spawn(centre, facing, half_height, clip)),
        }?;
        let centre = RoomPoint {
            x: dust.centre.x,
            y: dust.centre.y - RISE,
        };
        Some(Self { centre, ..dust })
    }

    pub(crate) fn placement(self, view: RoomPoint) -> DustPlacement {
        let Ok(left) = sprite_corner(self.centre.x, view.x) else {
            return DustPlacement::None;
        };
        let Ok(top) = sprite_corner(self.centre.y, view.y) else {
            return DustPlacement::HorizontalOnly { left };
        };
        DustPlacement::SmallSprite {
            left,
            top,
            look: self.look,
        }
    }
}
