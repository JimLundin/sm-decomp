use enum_map::EnumMap;
use types::Area;

use crate::landing_load::content::LandingContent;
use crate::landing_load::rules::{Rules, Run};
use crate::landing_load::state::{
    Bytes, ExploredMap, LandingLoadState, LoadPhase, MapCell, PreparedMap, SpriteProgress, Upload,
    UploadContent, UploadDestination,
};
use types::NamedStart;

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
pub enum Acceptance {
    Accepted,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drain {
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
    if state.phase != LoadPhase::Pending
        || required_map_cells(rules.first_map) != Some(state.first_map.cells().len())
        || required_map_cells(rules.second_map) != Some(state.second_map.cells().len())
    {
        return Opening::Refused;
    }
    state.selection = rules.arrival;
    state.explored = stored[rules.arrival.area].clone();
    state.colours.backdrop = rules.backdrop;
    fill(&mut state.first_map, rules.first_map, content);
    fill(&mut state.second_map, rules.second_map, content);
    let hud_length = content.lengths[UploadContent::HudGraphics];
    let hud = Upload {
        content: UploadContent::HudGraphics,
        destination: UploadDestination::HudPage,
        length: hud_length,
        accepted: hud_length,
    };
    state.finished.push(hud.content);
    state.phase = LoadPhase::Sprites(SpriteProgress::started(
        content.lengths[UploadContent::SpriteGraphics],
    ));
    Opening::Began {
        hud,
        view: LandingView::Loading,
    }
}

pub fn accept(
    state: &mut LandingLoadState,
    content: &LandingContent,
    bytes: Bytes,
) -> Result<Acceptance, Unsupported> {
    let LoadPhase::Sprites(progress) = state.phase else {
        return Ok(Acceptance::Refused);
    };
    let Some(next) = progress.accepting(bytes) else {
        return Ok(Acceptance::Refused);
    };
    if next.upload().accepted > content.readable_sprites {
        return Err(Unsupported);
    }
    state.phase = LoadPhase::Sprites(next);
    Ok(Acceptance::Accepted)
}

pub fn drain(state: &mut LandingLoadState) -> Drain {
    let LoadPhase::Sprites(progress) = state.phase else {
        return Drain::Refused;
    };
    if !progress.is_fully_accepted() {
        return Drain::Refused;
    }
    state.finished.push(progress.upload().content);
    state.phase = LoadPhase::Ready;
    Drain::Ready
}

fn required_map_cells(runs: &[Run]) -> Option<usize> {
    runs.iter()
        .try_fold(1_usize, |covered, run| covered.checked_add(run.cells))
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
