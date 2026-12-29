use crate::flight::state::VortexLook;
use core::num::Wrapping;
use types::program::Program;
use types::program::clip::Clip;

use crate::flight::state::{
    Drift, DriftingSprite, FlightSprites, Place, RushSpeed, SpriteWrap, StarRush, State,
    VortexSprite,
};
use render::plane::PlanePose;
use types::bounded::add_words;
use types::program::Cursor;
use types::{Fixed, Pair, Parts, fixed};

use types::program::clip;

const STAR_SPEED_RISE: i16 = 128;
const SPEED_TO_FRACTION: i32 = 256;
const DRIFT_WRAP_WIDTH: u16 = 512;

impl RushSpeed {
    const fn accelerated(self) -> Self {
        Self(
            add_words(self.0.cast_unsigned(), STAR_SPEED_RISE.cast_unsigned())
                .value
                .get()
                .cast_signed(),
        )
    }

    fn displacement(self) -> Fixed {
        Wrapping(
            i32::from(self.0)
                .strict_mul(SPEED_TO_FRACTION)
                .cast_unsigned(),
        )
    }
}

impl State {
    pub(crate) fn rush(&mut self) {
        if let Some(stars) = &mut self.sprites.rushing_stars {
            let step = stars.advance();
            let pose = self.pose;
            self.pose = PlanePose {
                scroll: shifted(pose.scroll, step),
                ..pose
            };
        }
    }
}

impl StarRush {
    fn advance(&mut self) -> Fixed {
        self.speed = self.speed.accelerated();
        let step = self.speed.displacement();
        self.place = shifted(self.place, step);
        step
    }
}

fn shifted(place: Place, step: Fixed) -> Place {
    Pair {
        x: place.x + step,
        y: place.y + step,
    }
}

impl FlightSprites {
    pub(crate) fn drift(&mut self) {
        let vortex = self.vortex.as_mut().map(|vortex| &mut vortex.motion);
        for sprite in self.drifting.values_mut().flatten().chain(vortex) {
            sprite.advance();
        }
    }

    pub(crate) fn advance_vortex(&mut self, program: &Program<Clip<VortexLook>>) {
        self.vortex = self.vortex.map(|vortex| VortexSprite {
            cursor: vortex
                .cursor
                .and_then(|cursor| vortex_turn(cursor, program)),
            ..vortex
        });
    }
}

impl Drift {
    const fn displacement(self) -> Fixed {
        Wrapping(self.0.cast_unsigned())
    }
}

impl DriftingSprite {
    fn advance(&mut self) {
        let x = self.place.x + self.drift.displacement();
        self.place = Pair {
            x: match self.wrap {
                SpriteWrap::Wraps => wrap_drift(x),
                SpriteWrap::RunsOn => x,
            },
            y: self.place.y,
        };
    }
}

fn wrap_drift(x: Fixed) -> Fixed {
    let Wrapping(pixel) = x.pixel();
    fixed(Wrapping(pixel % DRIFT_WRAP_WIDTH), x.sub())
}

pub(crate) fn vortex_turn(cursor: Cursor, program: &Program<Clip<VortexLook>>) -> Option<Cursor> {
    clip::run(cursor, program).after
}
