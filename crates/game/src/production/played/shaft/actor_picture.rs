use actors::clock::{ActorClock, Participation};
use actors::shaft::overlay::OverlayTurn;
use actors::shaft::picture::{
    Displacement, DrawView, FigureId, FigureRequest, PreScrollView, RoomPoint,
};
use actors::shaft::{ActorDrawVisit, ShaftActor};
use actors::slots::Slot;
use actors::vent::puff::{PuffFigure, VentFacing};
use actors::vent::{MountedVent, MountedVentParticipation};
use effects::quake::ActorShake;
use serde::{Deserialize, Serialize};
use types::{Pair, Px};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct VentClock {
    pub(super) clock: actors::clock::ActorClock,
}

impl VentClock {
    #[must_use]
    pub const fn state(&self) -> ActorClock {
        self.clock
    }
}

#[derive(Debug, Default)]
pub(in crate::production::played) struct ActorPictures {
    pub(in crate::production::played) overlay: Option<FigureRequest>,
    pub(in crate::production::played) vents: Vec<(VentFacing, PuffFigure, FigureRequest)>,
}

pub(in crate::production::played) const fn room_point(point: Pair<Px>) -> RoomPoint {
    RoomPoint {
        x: point.x.0,
        y: point.y.0,
    }
}

impl ActorPictures {
    pub(in crate::production::played) fn resolve(
        clocks: &mut Clocks,
        (overlay, radius): (OverlayTurn, u16),
        vents: impl Iterator<Item = (MountedVent, (Slot, Participation))>,
        (before, draw, refresh): (PreScrollView, DrawView, ActorShake),
    ) -> Self {
        let shown = overlay.figure.map(|centre| {
            (
                ShaftActor::Overlay {
                    centre: room_point(centre),
                    radius,
                },
                FigureId(0),
            )
        });
        let picture = ActorDrawVisit::schedule(Participation::Ran, shown, before)
            .and_then(|visit| visit.draw(&mut clocks.overlay, draw));
        if refresh.asked() {
            clocks.overlay.refresh(Participation::Ran);
        }
        let vents = vents
            .zip(&mut clocks.vents)
            .filter_map(|((vent, at), slot)| {
                vent_picture(vent, at, &mut slot.clock, (before, draw, refresh))
            })
            .collect();
        Self {
            overlay: picture,
            vents,
        }
    }
}

fn vent_picture(
    vent: MountedVent,
    (slot, turn): (Slot, Participation),
    clock: &mut ActorClock,
    (before, draw, refresh): (PreScrollView, DrawView, ActorShake),
) -> Option<(VentFacing, PuffFigure, FigureRequest)> {
    let request = vent.vent.shown_puff_figure().and_then(|figure| {
        let narrow = |value: i32| {
            let [lo, hi, ..] = value.to_le_bytes();
            i16::from_le_bytes([lo, hi])
        };
        let actor = ShaftActor::Vent {
            slot,
            mount: room_point(vent.vent.position),
            offset: Displacement {
                dx: narrow(vent.offset.0.x),
                dy: narrow(vent.offset.0.y),
            },
        };
        let visit = ActorDrawVisit::schedule(
            turn,
            Some((actor, FigureId(u16::from(figure.get())))),
            before,
        )?;
        Some((vent.vent.facing, figure, visit.draw(clock, draw)?))
    });
    if refresh.asked() {
        clock.refresh(turn);
    }
    request
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Clocks {
    pub(super) overlay: actors::clock::ActorClock,
    pub vents: Vec<VentClock>,
}

impl Clocks {
    pub(in crate::production::played) fn placed(vents: usize) -> Self {
        Self {
            overlay: ActorClock::default(),
            vents: vec![VentClock::default(); vents],
        }
    }

    #[must_use]
    pub const fn overlay(&self) -> ActorClock {
        self.overlay
    }
}

pub(super) const fn participation(turn: MountedVentParticipation) -> Participation {
    match turn {
        MountedVentParticipation::Ran { .. } => Participation::Ran,
        MountedVentParticipation::Skipped => Participation::Skipped,
    }
}
