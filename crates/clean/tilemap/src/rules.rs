use std::borrow::Cow;

use enum_map::EnumMap;
use types::{Heading, MetAs, Picture, Set, Way};

use types::room_cell::{CellKind, ReactingBody, RoomCell};

use crate::block_program::{Family, Script};
use crate::cells::{plain, resurface};
use crate::drawing::DrawLimits;
use crate::inputs::{HitBy, Motion};
use crate::report::Answer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub families: EnumMap<Family, Row<Family, Start>>,
    pub marked_nothing: EnumMap<MetAs, Row<MetAs, MarkedNothing>>,
    pub limits: DrawLimits,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<K, A: Clone + 'static> {
    pub member: K,
    pub touch: TouchRule<A>,
    pub hits: Cow<'static, [HitRule<A>]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TouchRule<A> {
    ByBody,
    Reacts { when: Starter, act: A },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Starter {
    Way(Way),
    Moving(Cow<'static, [Motion]>),
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitRule<A> {
    pub by: Cow<'static, [HitBy]>,
    pub on: Bodies,
    pub act: A,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bodies {
    Either,
    BlockOnly,
}

pub(crate) enum Response<A> {
    Act(A),
    LetsSamusThrough,
    Ignored,
}

#[derive(Clone, Copy)]
pub(crate) enum ReactionContact {
    Touch {
        way: Way,
        moving: Set<Motion>,
        capacity: ReactionCapacity,
    },
    Hit(HitBy),
    Inside,
}

impl<A> Response<A> {
    pub(crate) fn answer(self, body: ReactingBody, act: impl FnOnce(A) -> Answer) -> Answer {
        match self {
            Self::Act(done) => act(done),
            Self::LetsSamusThrough => Answer::Air,
            Self::Ignored => Answer::by_body(body),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReactionCapacity {
    Available,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkedNothing {
    HoldUntilRun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub script: Script,
    pub from: FirstStep,
    pub change: Change,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstStep {
    First,
    PastLeadingSound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    StopsReacting,
    BecomesAir,
    Stays,
}

const BREAKS: Start = Start {
    script: Script::Broken,
    from: FirstStep::First,
    change: Change::StopsReacting,
};

const BREAKS_QUIETLY: Start = Start {
    script: Script::Broken,
    from: FirstStep::PastLeadingSound,
    change: Change::StopsReacting,
};

const SHATTERS: Start = Start {
    script: Script::Broken,
    from: FirstStep::First,
    change: Change::BecomesAir,
};

const BURSTS: Start = Start {
    script: Script::Touched,
    from: FirstStep::First,
    change: Change::BecomesAir,
};

const REVEALS: Start = Start {
    script: Script::Revealed,
    from: FirstStep::First,
    change: Change::Stays,
};

impl Default for Rules {
    fn default() -> Self {
        Self {
            families: EnumMap::from_fn(family_rules),
            marked_nothing: EnumMap::from_fn(marked_nothing_rules),
            limits: DrawLimits::REFERENCE,
        }
    }
}

const fn family_rules(family: Family) -> Row<Family, Start> {
    match family {
        Family::Bomb => BOMB_BLOCKS,
        Family::Crumble => CRUMBLE_BLOCKS,
        Family::PowerBomb => POWER_BOMB_BLOCKS,
        Family::Shot => SHOT_BLOCKS,
        Family::Speed => SPEED_BLOCKS,
        Family::SuperMissile => SUPER_MISSILE_BLOCKS,
    }
}

const fn marked_nothing_rules(contact: MetAs) -> Row<MetAs, MarkedNothing> {
    match contact {
        MetAs::Bomb => NOTHING_AS_BOMB,
        MetAs::Crumble => NOTHING_AS_CRUMBLE,
        MetAs::Shot => NOTHING_AS_SHOT,
    }
}

const EVERY_HIT: Cow<'static, [HitBy]> = Cow::Borrowed(&[
    HitBy::Beam,
    HitBy::Bomb,
    HitBy::Grapple,
    HitBy::Missile,
    HitBy::PowerBomb,
    HitBy::SuperMissile,
]);

const BLASTS: Cow<'static, [HitBy]> = Cow::Borrowed(&[HitBy::Bomb, HitBy::PowerBomb]);

const BOMB: Cow<'static, [HitBy]> = Cow::Borrowed(&[HitBy::Bomb]);

const POWER_BOMB: Cow<'static, [HitBy]> = Cow::Borrowed(&[HitBy::PowerBomb]);

const SUPER_MISSILE: Cow<'static, [HitBy]> = Cow::Borrowed(&[HitBy::SuperMissile]);

const AT_SPEED: Cow<'static, [Motion]> = Cow::Borrowed(&[Motion::Dashing, Motion::Shinesparking]);

const BOMB_BLOCK_MOTIONS: Cow<'static, [Motion]> = Cow::Borrowed(&[
    Motion::Dashing,
    Motion::Shinesparking,
    Motion::ScrewAttacking,
]);

const BOMB_BLOCKS: Row<Family, Start> = Row {
    member: Family::Bomb,
    touch: TouchRule::Reacts {
        when: Starter::Moving(BOMB_BLOCK_MOTIONS),
        act: BURSTS,
    },
    hits: Cow::Borrowed(&[
        HitRule {
            by: BOMB,
            on: Bodies::Either,
            act: BREAKS_QUIETLY,
        },
        HitRule {
            by: POWER_BOMB,
            on: Bodies::Either,
            act: BREAKS,
        },
    ]),
};

const CRUMBLE_BLOCKS: Row<Family, Start> = Row {
    member: Family::Crumble,
    touch: TouchRule::Reacts {
        when: Starter::Way(Way::Move(Heading::Down)),
        act: BREAKS,
    },
    hits: Cow::Borrowed(&[HitRule {
        by: BOMB,
        on: Bodies::BlockOnly,
        act: REVEALS,
    }]),
};

const POWER_BOMB_BLOCKS: Row<Family, Start> = Row {
    member: Family::PowerBomb,
    touch: TouchRule::ByBody,
    hits: Cow::Borrowed(&[
        HitRule {
            by: POWER_BOMB,
            on: Bodies::Either,
            act: BREAKS,
        },
        HitRule {
            by: BOMB,
            on: Bodies::Either,
            act: REVEALS,
        },
    ]),
};

const SHOT_BLOCKS: Row<Family, Start> = Row {
    member: Family::Shot,
    touch: TouchRule::ByBody,
    hits: Cow::Borrowed(&[HitRule {
        by: EVERY_HIT,
        on: Bodies::Either,
        act: BREAKS,
    }]),
};

const SPEED_BLOCKS: Row<Family, Start> = Row {
    member: Family::Speed,
    touch: TouchRule::Reacts {
        when: Starter::Moving(AT_SPEED),
        act: SHATTERS,
    },
    hits: Cow::Borrowed(&[HitRule {
        by: BOMB,
        on: Bodies::BlockOnly,
        act: REVEALS,
    }]),
};

const SUPER_MISSILE_BLOCKS: Row<Family, Start> = Row {
    member: Family::SuperMissile,
    touch: TouchRule::ByBody,
    hits: Cow::Borrowed(&[
        HitRule {
            by: SUPER_MISSILE,
            on: Bodies::Either,
            act: BREAKS,
        },
        HitRule {
            by: BOMB,
            on: Bodies::Either,
            act: REVEALS,
        },
    ]),
};

const NOTHING_AS_BOMB: Row<MetAs, MarkedNothing> = Row {
    member: MetAs::Bomb,
    touch: TouchRule::Reacts {
        when: Starter::Any,
        act: MarkedNothing::HoldUntilRun,
    },
    hits: Cow::Borrowed(&[HitRule {
        by: EVERY_HIT,
        on: Bodies::Either,
        act: MarkedNothing::HoldUntilRun,
    }]),
};

const NOTHING_AS_CRUMBLE: Row<MetAs, MarkedNothing> = Row {
    member: MetAs::Crumble,
    touch: TouchRule::Reacts {
        when: Starter::Any,
        act: MarkedNothing::HoldUntilRun,
    },
    hits: Cow::Borrowed(&[HitRule {
        by: BLASTS,
        on: Bodies::BlockOnly,
        act: MarkedNothing::HoldUntilRun,
    }]),
};

const NOTHING_AS_SHOT: Row<MetAs, MarkedNothing> = Row {
    member: MetAs::Shot,
    touch: TouchRule::ByBody,
    hits: Cow::Borrowed(&[HitRule {
        by: EVERY_HIT,
        on: Bodies::Either,
        act: MarkedNothing::HoldUntilRun,
    }]),
};

impl<K, A: Copy> Row<K, A> {
    pub(crate) fn response(&self, contact: ReactionContact, body: ReactingBody) -> Response<A> {
        match contact {
            ReactionContact::Touch {
                way,
                moving,
                capacity,
            } => self.touch.respond(way, moving, capacity),
            ReactionContact::Hit(by) => self.hit(by, body),
            ReactionContact::Inside => Response::Ignored,
        }
    }

    fn hit(&self, by: HitBy, body: ReactingBody) -> Response<A> {
        let Some(hit) = self
            .hits
            .iter()
            .find(|hit| hit.by.contains(&by) && hit.on.is_striking(body))
        else {
            return Response::Ignored;
        };
        Response::Act(hit.act)
    }
}

impl<A: Copy> TouchRule<A> {
    fn respond(&self, way: Way, moving: Set<Motion>, capacity: ReactionCapacity) -> Response<A> {
        match (self, capacity) {
            (Self::Reacts { .. }, ReactionCapacity::Full) => Response::LetsSamusThrough,
            (Self::Reacts { when, act }, ReactionCapacity::Available) => {
                Self::started(when, act, way, moving)
            }
            (Self::ByBody, _) => Response::Ignored,
        }
    }

    fn started(when: &Starter, act: &A, way: Way, moving: Set<Motion>) -> Response<A> {
        if when.can_start(way, moving) {
            Response::Act(act.to_owned())
        } else {
            Response::Ignored
        }
    }
}

impl Starter {
    #[must_use]
    pub fn can_start(&self, way: Way, moving: Set<Motion>) -> bool {
        match self {
            &Self::Way(starting) => starting == way,
            Self::Moving(motions) => motions.iter().any(|&motion| moving.contains(motion)),
            Self::Any => true,
        }
    }
}

impl Bodies {
    #[must_use]
    pub const fn is_striking(self, body: ReactingBody) -> bool {
        matches!(
            (self, body),
            (Self::Either, _) | (Self::BlockOnly, ReactingBody::Block)
        )
    }
}

impl Change {
    pub(crate) const fn apply(
        self,
        cell: &mut RoomCell,
        body: ReactingBody,
        whole_look: Option<Picture>,
    ) {
        if let Some(kind) = self.becomes(body) {
            resurface(cell, kind, whole_look);
        }
    }

    const fn becomes(self, body: ReactingBody) -> Option<CellKind> {
        match self {
            Self::StopsReacting => Some(plain(body)),
            Self::BecomesAir => Some(CellKind::Air),
            Self::Stays => None,
        }
    }
}

#[cfg(test)]
mod tests;
