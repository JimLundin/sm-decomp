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
use crate::vent::figures::{VentDrawStyle, VentFigures};
use render::sprite::SpriteDrawRequest;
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
        let (origin, order) = self.actor.place(clock, view)?;
        Some(FigureRequest {
            figure: self.figure,
            origin,
            order,
        })
    }
}

impl ShaftActor {
    fn place(
        self,
        clock: &mut ActorClock,
        view: DrawView,
    ) -> Option<(picture::ScreenPoint, ShaftPictureOrder)> {
        match self {
            Self::Overlay { centre, .. } => {
                let shift = Displacement {
                    dx: clock.spend_shake(),
                    dy: 0,
                };
                Some((
                    centre.relative_to(view.0).shifted(shift),
                    ShaftPictureOrder::Overlay,
                ))
            }
            Self::Vent {
                slot,
                mount,
                offset,
            } => Some((
                view.mounted_origin(mount, offset, clock)?,
                ShaftPictureOrder::Vent(slot),
            )),
        }
    }
}

fn overlay_in_view(centre: RoomPoint, radius: u16, view: PreScrollView) -> bool {
    let relative = centre.relative_to(view.0);
    let radius = i32::from(radius);
    (radius.saturating_neg()..=OVERLAY_RIGHT.saturating_add(radius))
        .contains(&i32::from(relative.x))
        && (OVERLAY_TOP..=OVERLAY_BOTTOM).contains(&relative.y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaftDrawViews {
    pub before: PreScrollView,
    pub draw: DrawView,
    pub refresh: ActorShake,
}

#[derive(Debug, Default)]
pub struct ActorPictures<'figure> {
    pub overlay: Option<FigureRequest>,
    pub vents: Vec<(Slot, SpriteDrawRequest<'figure>)>,
}

impl<'figure> ActorPictures<'figure> {
    #[must_use]
    pub fn resolve(
        actors: &mut StationActors,
        (overlay, radius): (OverlayTurn, u16),
        turns: &[ActorTurn],
        (views, (figures, style)): (
            ShaftDrawViews,
            (&'figure VentFigures, impl Fn(Slot) -> VentDrawStyle),
        ),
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
        let picture = ActorDrawVisit::schedule(Participation::Ran, shown, views.before)
            .and_then(|visit| visit.draw(&mut head.clock, views.draw));
        if views.refresh.asked() {
            head.clock.refresh(Participation::Ran);
        }
        let mut vents = Vec::new();
        for (at, turn) in mounted {
            let vent = actors.mounted_vent_mut(at)?;
            let request = vent_picture(vent, turn, views, (figures, || style(at)));
            vents.extend(request.map(|request| (at, request)));
        }
        Some(Self {
            overlay: picture,
            vents,
        })
    }
}

fn vent_picture<'figure>(
    vent: &mut MountedVent,
    turn: Participation,
    views: ShaftDrawViews,
    (figures, style): (&'figure VentFigures, impl FnOnce() -> VentDrawStyle),
) -> Option<SpriteDrawRequest<'figure>> {
    let request = match turn {
        Participation::Ran => vent.draw(figures, views.draw, style),
        Participation::Skipped => None,
    };
    if views.refresh.asked() {
        vent.clock.refresh(turn);
    }
    request
}
