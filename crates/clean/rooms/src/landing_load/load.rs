use enum_map::EnumMap;
use types::Area;

use crate::landing_load::content::LandingContent;
use crate::landing_load::rules::{Rules, Run};
use crate::landing_load::state::{
    Bytes, Colours, ExploredMap, LandingLoadState, LoadPhase, MapCell, PreparedMap, SpriteProgress,
    Upload, UploadContent, UploadDestination,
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
pub enum Unsupported {
    UnreadableSprites,
}

pub fn open(
    state: &mut LandingLoadState,
    rules: &Rules,
    content: &LandingContent,
    stored: &EnumMap<Area, ExploredMap>,
) -> Opening {
    state.open(rules, content, stored)
}

pub fn accept(
    state: &mut LandingLoadState,
    content: &LandingContent,
    bytes: Bytes,
) -> Result<Acceptance, Unsupported> {
    state.accept(content, bytes)
}

pub fn drain(state: &mut LandingLoadState) -> Drain {
    state.drain()
}

impl LandingLoadState {
    fn open(
        &mut self,
        rules: &Rules,
        content: &LandingContent,
        stored: &EnumMap<Area, ExploredMap>,
    ) -> Opening {
        if self.destination == NamedStart::LandingSite {
            self.open_landing_site(rules, content, stored)
        } else {
            Opening::OtherLoad
        }
    }

    fn open_landing_site(
        &mut self,
        rules: &Rules,
        content: &LandingContent,
        stored: &EnumMap<Area, ExploredMap>,
    ) -> Opening {
        if self.can_begin(rules) {
            self.begin(rules, content, stored)
        } else {
            Opening::Refused
        }
    }

    fn can_begin(&self, rules: &Rules) -> bool {
        self.phase == LoadPhase::Pending
            && required_map_cells(&rules.first_map) == Some(self.first_map.cells().len())
            && required_map_cells(&rules.second_map) == Some(self.second_map.cells().len())
    }

    fn begin(
        &mut self,
        rules: &Rules,
        content: &LandingContent,
        stored: &EnumMap<Area, ExploredMap>,
    ) -> Opening {
        self.selection = rules.arrival;
        self.explored = stored[rules.arrival.area].clone();
        let colours = self.colours;
        self.colours = Colours {
            backdrop: rules.backdrop,
            ..colours
        };
        self.first_map = filled(&self.first_map, &rules.first_map, content);
        self.second_map = filled(&self.second_map, &rules.second_map, content);
        let hud_length = content.lengths[UploadContent::HudGraphics];
        let hud = Upload {
            content: UploadContent::HudGraphics,
            destination: UploadDestination::HudPage,
            length: hud_length,
            accepted: hud_length,
        };
        self.finished.push(hud.content);
        self.phase = LoadPhase::Sprites(SpriteProgress::started(
            content.lengths[UploadContent::SpriteGraphics],
        ));
        Opening::Began {
            hud,
            view: LandingView::Loading,
        }
    }

    fn accept(
        &mut self,
        content: &LandingContent,
        bytes: Bytes,
    ) -> Result<Acceptance, Unsupported> {
        let LoadPhase::Sprites(progress) = self.phase else {
            return Ok(Acceptance::Refused);
        };
        let Some(next) = progress.accepting(bytes) else {
            return Ok(Acceptance::Refused);
        };
        if next.upload().accepted > content.readable_sprites {
            Err(Unsupported::UnreadableSprites)
        } else {
            self.phase = LoadPhase::Sprites(next);
            Ok(Acceptance::Accepted)
        }
    }

    fn drain(&mut self) -> Drain {
        let LoadPhase::Sprites(progress) = self.phase else {
            return Drain::Refused;
        };
        if progress.is_fully_accepted() {
            self.finished.push(progress.upload().content);
            self.phase = LoadPhase::Ready;
            Drain::Ready
        } else {
            Drain::Refused
        }
    }
}

fn required_map_cells(runs: &[Run]) -> Option<usize> {
    runs.iter()
        .try_fold(1_usize, |covered, run| covered.checked_add(run.cells))
}

fn filled(map: &PreparedMap, runs: &[Run], content: &LandingContent) -> PreparedMap {
    map.overlaid(
        runs.iter()
            .flat_map(|run| std::iter::repeat_n(run_cell(run, content), run.cells))
            .collect(),
    )
}

fn run_cell(run: &Run, content: &LandingContent) -> MapCell {
    MapCell {
        tile: content.fills[run.tile],
        row: run.row,
        priority: run.priority,
    }
}
