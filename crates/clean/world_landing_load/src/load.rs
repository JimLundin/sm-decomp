//! The load's receipts: a work opening begins it, and the platform's progress carries its
//! uploads through to `Ready`.
//!
//! Spec: `LoadProgresses`, order that matters. The opening does everything up to the sprite
//! upload in one step (selection, display settings, prepared maps, the whole HUD upload), so at
//! any cut where the sprite graphics have accepted a byte all of those have happened. Nothing
//! here uploads a tilemap: that comes after `Ready`, in later work.

use enum_map::EnumMap;
use types::Area;
use types::landing_load::{
    Bytes, Destination, ExploredMap, LandingLoadState, LoadPhase, MapCell, PreparedMap, Upload,
    UploadContent, UploadDestination,
};

use crate::content::LandingContent;
use crate::rules::{Rules, Run};

/// What a work opening did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    /// Spec: `LoadSelectsCrateria`. The load began. The caller draws once from the shared random
    /// sequence and carries out `hud` in full, to its drain. Spec: `LoadingStaysBlank`: the
    /// caller keeps every object and the palette, leaves no sprite waiting for the next
    /// publication and requests no publication, so the last one stays in force.
    Began {
        /// The HUD graphics upload, carried out whole at the opening.
        hud: Upload,
    },
    /// Spec: `LoadSelectsCrateria`. The pending destination is not the Landing Site: the opening
    /// is that destination's load's, and this load did nothing. It is not a refusal.
    OtherLoad,
    /// The load has already begun: the opening is refused and nothing changed.
    Refused,
}

/// What the platform's report of an upload's progress did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    /// The upload's accepted count rose; the phase stays `Sprites`.
    Accepted,
    /// The sprite upload drained after its last byte: the load is `Ready`.
    Ready,
    /// The report was out of phase: refused, and nothing changed.
    Refused,
}

/// Spec: `LoadProgresses`, the Boundary. Progress within the upload's length but past the
/// readable sprite graphics source: outside what the model covers. Nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported;

/// A work opening comes: a pending Landing Site load begins.
///
/// Spec: `LoadSelectsCrateria`, `LoadingStaysBlank`, `LandedViewPrepared`, `LoadProgresses`. The
/// load selects the rules' area and entrance and makes that area's stored explored map the
/// active one, sets the landed view's settings live and waiting, blacks the backdrop (queued
/// colour writes stay), fills the prepared maps, finishes the HUD upload and starts the sprite
/// upload. Another destination's opening is not this load's; an opening once the load has begun
/// is refused.
pub fn open(
    state: &mut LandingLoadState,
    rules: &Rules,
    content: &LandingContent,
    stored: &EnumMap<Area, ExploredMap>,
) -> Opening {
    if state.destination != Destination::LandingSite {
        return Opening::OtherLoad;
    }
    if state.phase != LoadPhase::Pending {
        return Opening::Refused;
    }
    state.selection = rules.arrival;
    state.explored = stored[rules.arrival.area].clone();
    state.display.live = rules.landed_view;
    state.display.next = rules.landed_view;
    state.colours.backdrop = rules.backdrop;
    fill(&mut state.first_map, rules.first_map, content);
    fill(&mut state.second_map, rules.second_map, content);
    let hud = Upload {
        accepted: content.lengths[UploadContent::HudGraphics],
        ..started(UploadContent::HudGraphics, content)
    };
    state.finished.push(hud.content);
    state.phase = LoadPhase::Sprites(started(UploadContent::SpriteGraphics, content));
    Opening::Began { hud }
}

/// The platform accepted `bytes` more of the upload in progress.
///
/// Spec: `LoadProgresses`. Within the upload's length the count rises, even to the last byte
/// without a drain. Before the load begins, once it is `Ready`, or past the length (whether or
/// not also past the readable source), the report is refused.
///
/// # Errors
///
/// [`Unsupported`] when the new count is within the length but past the readable sprite source.
pub fn accept(
    state: &mut LandingLoadState,
    content: &LandingContent,
    bytes: Bytes,
) -> Result<Progress, Unsupported> {
    let LoadPhase::Sprites(upload) = &mut state.phase else {
        return Ok(Progress::Refused);
    };
    let Some(accepted) = upload
        .accepted
        .0
        .checked_add(bytes.0)
        .filter(|&accepted| accepted <= upload.length.0)
    else {
        return Ok(Progress::Refused);
    };
    if accepted > content.readable_sprites.0 {
        return Err(Unsupported);
    }
    upload.accepted = Bytes(accepted);
    Ok(Progress::Accepted)
}

/// The platform reports the upload in progress drained.
///
/// Spec: `LoadProgresses`. After its last byte it joins the finished uploads and the load is
/// `Ready`; before it, or with no upload in progress, the report is refused.
pub fn drain(state: &mut LandingLoadState) -> Progress {
    let LoadPhase::Sprites(upload) = state.phase else {
        return Progress::Refused;
    };
    if upload.accepted != upload.length {
        return Progress::Refused;
    }
    state.finished.push(upload.content);
    state.phase = LoadPhase::Ready;
    Progress::Ready
}

/// Spec: `LoadProgresses`. Where each content uploads to.
const fn destination(content: UploadContent) -> UploadDestination {
    match content {
        UploadContent::HudGraphics => UploadDestination::HudPage,
        UploadContent::SpriteGraphics => UploadDestination::SpritePage,
    }
}

/// An upload of `upload` to its destination, nothing yet accepted.
fn started(upload: UploadContent, content: &LandingContent) -> Upload {
    Upload {
        content: upload,
        destination: destination(upload),
        length: content.lengths[upload],
        accepted: Bytes(0),
    }
}

/// Spec: `LandedViewPrepared`. Fills the map's cells with the runs in order, unflipped; the cells
/// after the last run keep what they held.
fn fill(map: &mut PreparedMap, runs: &[Run], content: &LandingContent) {
    let mut cells = map.cells_mut().iter_mut();
    for run in runs {
        let filled = MapCell {
            tile: content.fills[run.tile],
            row: run.row,
            priority: run.priority,
        };
        for cell in cells.by_ref().take(run.cells) {
            *cell = filled;
        }
    }
}
