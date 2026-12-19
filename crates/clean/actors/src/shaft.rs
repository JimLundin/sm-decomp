pub mod lights;
pub mod look;
pub mod overlay;
pub mod pad;
pub mod picture;
pub mod rotation;

use crate::clock::{ActorClock, Participation};
use crate::population::roster::{ActorTurn, StationActors};
use crate::shaft::overlay::OverlayTurn;
use crate::shaft::picture::{
    Displacement, DrawView, FigureId, FigureRequest, PreScrollView, RoomPoint, ShaftPictureOrder,
};
use crate::slots::Slot;
use crate::vent::MountedVent;
use crate::vent::puff::{PuffFigure, VentFacing};
use types::quake::ActorShake;

const OVERLAY_RIGHT: i32 = 256;
const OVERLAY_TOP: i16 = -8;
const OVERLAY_BOTTOM: i16 = 248;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaftActor {
    Overlay {
        centre: RoomPoint,
        radius: u16,
    },
    Vent {
        slot: Slot,
        mount: RoomPoint,
        offset: Displacement,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub struct ActorDrawVisit {
    actor: ShaftActor,
    figure: FigureId,
}

impl ActorDrawVisit {
    #[must_use]
    pub fn schedule(
        participation: Participation,
        shown: Option<(ShaftActor, FigureId)>,
        view: PreScrollView,
    ) -> Option<Self> {
        let (actor, figure) = shown?;
        if participation == Participation::Skipped {
            return None;
        }
        if let ShaftActor::Overlay { centre, radius } = actor
            && !overlay_in_view(centre, radius, view)
        {
            return None;
        }
        Some(Self { actor, figure })
    }

    #[must_use]
    pub fn draw(self, clock: &mut ActorClock, view: DrawView) -> Option<FigureRequest> {
        let shift = Displacement {
            dx: clock.spend_shake(),
            dy: 0,
        };
        let (origin, order) = match self.actor {
            ShaftActor::Overlay { centre, .. } => (
                centre.relative_to(view.0).shifted(shift),
                ShaftPictureOrder::Overlay,
            ),
            ShaftActor::Vent {
                slot,
                mount,
                offset,
            } => (
                mount.relative_to(view.0).shifted(offset).shifted(shift),
                ShaftPictureOrder::Vent(slot),
            ),
        };
        if matches!(order, ShaftPictureOrder::Vent(_)) && !origin.in_picture_window() {
            return None;
        }
        Some(FigureRequest {
            figure: self.figure,
            origin,
            order,
        })
    }
}

fn overlay_in_view(centre: RoomPoint, radius: u16, view: PreScrollView) -> bool {
    let relative = centre.relative_to(view.0);
    let radius = i32::from(radius);
    (radius.saturating_neg()..=OVERLAY_RIGHT.saturating_add(radius))
        .contains(&i32::from(relative.x))
        && (OVERLAY_TOP..=OVERLAY_BOTTOM).contains(&relative.y)
}

#[derive(Debug, Default)]
pub struct ActorPictures {
    pub overlay: Option<FigureRequest>,
    pub vents: Vec<(VentFacing, PuffFigure, FigureRequest)>,
}

impl ActorPictures {
    #[must_use]
    pub fn resolve(
        actors: &mut StationActors,
        (overlay, radius): (OverlayTurn, u16),
        turns: &[ActorTurn],
        (before, draw, refresh): (PreScrollView, DrawView, ActorShake),
    ) -> Option<Self> {
        let mounted = turns
            .iter()
            .filter_map(|turn| Some((turn.at, turn.vent?.mounted()?.participation())));
        if !mounted
            .clone()
            .map(|(at, _)| at)
            .eq(actors.mounted_vents().map(|(at, _)| at))
        {
            return None;
        }
        let head = actors.overlay_mut()?;
        let shown = overlay.figure.map(|centre| {
            (
                ShaftActor::Overlay {
                    centre: centre.into(),
                    radius,
                },
                FigureId(0),
            )
        });
        let picture = ActorDrawVisit::schedule(Participation::Ran, shown, before)
            .and_then(|visit| visit.draw(&mut head.clock, draw));
        if refresh.asked() {
            head.clock.refresh(Participation::Ran);
        }
        let mut vents = Vec::new();
        for at in mounted {
            let vent = actors.mounted_vent_mut(at.0)?;
            vents.extend(vent_picture(vent, at, (before, draw, refresh)));
        }
        Some(Self {
            overlay: picture,
            vents,
        })
    }
}

fn vent_picture(
    vent: &mut MountedVent,
    (slot, turn): (Slot, Participation),
    (before, draw, refresh): (PreScrollView, DrawView, ActorShake),
) -> Option<(VentFacing, PuffFigure, FigureRequest)> {
    let request = vent.vent.shown_puff_figure().and_then(|figure| {
        let narrow = |value: i32| {
            let [lo, hi, ..] = value.to_le_bytes();
            i16::from_le_bytes([lo, hi])
        };
        let actor = ShaftActor::Vent {
            slot,
            mount: vent.vent.position.into(),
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
        Some((vent.vent.facing, figure, visit.draw(&mut vent.clock, draw)?))
    });
    if refresh.asked() {
        vent.clock.refresh(turn);
    }
    request
}
