use super::Fault;
use crate::production::world::Room;
use actors::population::stage::{ShakeLayers, ShakeMotion, ShakeStart};
use effects::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize, ShakeOrder};
use types::Hitbox;

pub(super) fn order(start: ShakeStart) -> Result<ShakeOrder, Fault> {
    let size = u8::try_from(start.shake.strength)
        .ok()
        .and_then(QuakeSize::new)
        .ok_or(Fault::Quake)?;
    let reach = match start.layers {
        ShakeLayers::Whole => QuakeReach::Whole,
        ShakeLayers::Back => QuakeReach::Back,
    };
    Ok(ShakeOrder::Start {
        kind: QuakeKind {
            reach,
            size,
            direction: match start.motion {
                ShakeMotion::Diagonal => QuakeDirection::Diagonal,
                ShakeMotion::Sideways => QuakeDirection::Sideways,
            },
        },
        frames: QuakeDuration(start.shake.length),
    })
}

pub(super) struct WithDoors<'a> {
    geometry: Room<'a>,
    solid: Vec<Hitbox>,
}

impl<'a> WithDoors<'a> {
    pub(super) fn new(geometry: Room<'a>, blocking: &[Hitbox]) -> Self {
        Self {
            solid: geometry.enemies.iter().chain(blocking).copied().collect(),
            geometry,
        }
    }
}

impl types::World for WithDoors<'_> {
    type Reason = tilemap::MotionRefusal;

    fn span(&self, span: types::Span) -> impl FnMut() -> Result<types::Block, Self::Reason> {
        types::World::span(&self.geometry, span)
    }

    fn lets_through(&self, cell: types::Cell, way: types::Way) -> Result<bool, Self::Reason> {
        types::World::lets_through(&self.geometry, cell, way)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.solid
    }
}

#[cfg(test)]
mod tests;
