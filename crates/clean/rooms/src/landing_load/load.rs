use enum_map::EnumMap;
use types::Area;

use crate::landing_load::content::LandingContent;
use crate::landing_load::rules::{Rules, Run};
use crate::landing_load::state::{
    Bytes, ExploredMap, LandingLoadState, LoadPhase, MapCell, PreparedMap, Upload, UploadContent,
    UploadDestination,
};
use crate::named_start::NamedStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandingView {
    Loading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Began { hud: Upload, view: LandingView },
    OtherLoad,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Accepted,
    Ready,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsupported;

pub fn open(
    state: &mut LandingLoadState,
    rules: &Rules,
    content: &LandingContent,
    stored: &EnumMap<Area, ExploredMap>,
) -> Opening {
    if state.destination != NamedStart::LandingSite {
        return Opening::OtherLoad;
    }
    if state.phase != LoadPhase::Pending {
        return Opening::Refused;
    }
    state.selection = rules.arrival;
    state.explored = stored[rules.arrival.area].clone();
    state.colours.backdrop = rules.backdrop;
    fill(&mut state.first_map, rules.first_map, content);
    fill(&mut state.second_map, rules.second_map, content);
    let hud = Upload {
        accepted: content.lengths[UploadContent::HudGraphics],
        ..started(UploadContent::HudGraphics, content)
    };
    state.finished.push(hud.content);
    state.phase = LoadPhase::Sprites(started(UploadContent::SpriteGraphics, content));
    Opening::Began {
        hud,
        view: LandingView::Loading,
    }
}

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

const fn destination(content: UploadContent) -> UploadDestination {
    match content {
        UploadContent::HudGraphics => UploadDestination::HudPage,
        UploadContent::SpriteGraphics => UploadDestination::SpritePage,
    }
}

fn started(upload: UploadContent, content: &LandingContent) -> Upload {
    Upload {
        content: upload,
        destination: destination(upload),
        length: content.lengths[upload],
        accepted: Bytes(0),
    }
}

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
