use super::Fault;
use actors::population::stage::{ShakeLayers, ShakeMotion, ShakeStart};
use effects::quake::{QuakeDirection, QuakeDuration, QuakeKind, QuakeReach, QuakeSize, ShakeOrder};
use tilemap::RoomWorld;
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
    geometry: RoomWorld<'a>,
    solid: Vec<Hitbox>,
}

impl<'a> WithDoors<'a> {
    pub(super) fn movement(&self) -> RoomWorld<'_> {
        let RoomWorld { cells, content, .. } = self.geometry;
        RoomWorld {
            cells,
            content,
            enemies: &self.solid,
        }
    }

    pub(super) fn new(geometry: RoomWorld<'a>, blocking: &[Hitbox]) -> Self {
        Self {
            solid: geometry.enemies.iter().chain(blocking).copied().collect(),
            geometry,
        }
    }
}

impl types::World for WithDoors<'_> {
    type Reason = tilemap::MotionRefusal;

    fn span_cell(&self, span: types::Span, number: usize) -> Result<types::SpanCell, Self::Reason> {
        types::World::span_cell(&self.geometry, span, number)
    }

    fn inside_sample(&self, cell: types::GridCell) -> Result<types::SpanCell, Self::Reason> {
        tilemap::admit_scroll_inside(cell)?;
        self.geometry.inside_sample(cell)
    }

    fn lets_through(
        &self,
        cell: types::Cell,
        way: types::Way,
    ) -> Result<types::TouchPassage, Self::Reason> {
        types::World::lets_through(&self.geometry, cell, way)
    }

    fn solid_enemies(&self) -> &[Hitbox] {
        &self.solid
    }
}

#[cfg(test)]
mod tests;
