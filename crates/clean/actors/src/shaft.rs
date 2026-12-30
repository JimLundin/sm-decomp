pub mod lights;
pub mod look;
pub mod overlay;
pub mod pad;
pub mod picture;
pub mod rotation;

use crate::clock::{ActorClock, Participation};
use crate::population::roster::{ActorTurn, StationActors};
use crate::shaft::overlay::{OverlayFigure, OverlayTurn};
use crate::shaft::picture::{
    Displacement, DrawView, FigureId, FigureRequest, PreScrollView, RoomPoint, ShaftPictureOrder,
};
use crate::slots::Slot;
use crate::vent::figures::VentDrawStyle;
use crate::vent::{MountedVent, VentContent};
use render::sprite::SpriteDrawRequest;
use types::quake::ActorShake;

const OVERLAY_RIGHT: i32 = 256;
const OVERLAY_TOP: i16 = -8;
const OVERLAY_BOTTOM: i16 = 248;

#[derive(Debug, PartialEq, Eq)]
pub struct ActorDrawVisit {
    centre: RoomPoint,
    figure: FigureId,
}

impl ActorDrawVisit {
    #[must_use]
    pub fn schedule(
        participation: Participation,
        shown: Option<OverlayFigure>,
        radius: u16,
        view: PreScrollView,
    ) -> Option<Self> {
        let visible = shown?;
        let centre = visible.anchor.into();
        if participation == Participation::Skipped || !is_overlay_visible(centre, radius, view) {
            None
        } else {
            Some(Self {
                centre,
                figure: visible.figure,
            })
        }
    }

    #[must_use]
    pub fn draw(self, clock: &mut ActorClock, view: DrawView) -> FigureRequest {
        let shift = Displacement {
            dx: clock.spend_shake(),
            dy: 0,
        };
        FigureRequest {
            figure: self.figure,
            origin: view.on_screen(self.centre) + shift,
            order: ShaftPictureOrder::Overlay,
        }
    }
}

fn is_overlay_visible(centre: RoomPoint, radius: u16, view: PreScrollView) -> bool {
    let relative = view.on_screen(centre);
    let extent = i32::from(radius);
    (extent.saturating_neg()..=OVERLAY_RIGHT.saturating_add(extent))
        .contains(&i32::from(relative.x))
        && (OVERLAY_TOP..=OVERLAY_BOTTOM).contains(&relative.y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaftDrawViews {
    pub before: PreScrollView,
    pub draw: DrawView,
    pub refresh: ActorShake,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct ActorPictures {
    pub overlay: Option<FigureRequest>,
    pub vents: Vec<VentPicture>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct VentPicture {
    pub slot: Slot,
    pub request: SpriteDrawRequest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShownOverlay {
    pub turn: OverlayTurn,
    pub radius: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct VentDrawing<'figure, Style> {
    pub views: ShaftDrawViews,
    pub content: &'figure VentContent,
    pub style: Style,
}

struct UnmountedVent;

struct MountedVentVisit {
    slot: Slot,
    participation: Participation,
}

impl MountedVentVisit {
    fn from_turn(turn: &ActorTurn) -> Option<Self> {
        Some(Self {
            slot: turn.at,
            participation: turn.vent()?.mounted()?.participation(),
        })
    }

    fn picture(
        &self,
        actors: &mut StationActors,
        drawing: &VentDrawing<'_, impl Fn(Slot) -> VentDrawStyle>,
    ) -> Result<Option<VentPicture>, UnmountedVent> {
        let vent = actors.mounted_vent_mut(self.slot).ok_or(UnmountedVent)?;
        Ok(self.vent_picture(vent, drawing).map(|request| VentPicture {
            slot: self.slot,
            request,
        }))
    }

    fn vent_picture(
        &self,
        vent: &mut MountedVent,
        drawing: &VentDrawing<'_, impl Fn(Slot) -> VentDrawStyle>,
    ) -> Option<SpriteDrawRequest> {
        let views = drawing.views;
        let request = match self.participation {
            Participation::Ran => {
                vent.draw(drawing.content, views.draw, || (drawing.style)(self.slot))
            }
            Participation::Skipped => None,
        };
        if views.refresh.is_asked() {
            vent.clock.refresh(self.participation);
        }
        request
    }
}

impl ActorPictures {
    #[must_use]
    pub fn resolve(
        actors: &mut StationActors,
        overlay: ShownOverlay,
        turns: &[ActorTurn],
        drawing: &VentDrawing<'_, impl Fn(Slot) -> VentDrawStyle>,
    ) -> Option<Self> {
        let mounted = turns.iter().filter_map(MountedVentVisit::from_turn);
        if !mounted
            .clone()
            .map(|visit| visit.slot)
            .eq(actors.mounted_vents().map(|vent| vent.slot))
        {
            return None;
        }
        let head = actors.overlay_mut()?;
        let views = drawing.views;
        let picture = ActorDrawVisit::schedule(
            Participation::Ran,
            overlay.turn.figure,
            overlay.radius,
            views.before,
        )
        .map(|visit| visit.draw(&mut head.clock, views.draw));
        if views.refresh.is_asked() {
            head.clock.refresh(Participation::Ran);
        }
        let vents = mounted
            .map(|visit| visit.picture(actors, drawing))
            .collect::<Result<Vec<_>, UnmountedVent>>()
            .ok()?;
        Some(Self {
            overlay: picture,
            vents: vents.into_iter().flatten().collect(),
        })
    }
}
