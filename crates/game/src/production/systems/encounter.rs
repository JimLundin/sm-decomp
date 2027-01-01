use crate::content::encounter::Sources;
use crate::production::played::{Content, Fault, Rules, State, warning};
use actors::population::WarningVisit;
use actors::population::encounter::{WarningEncounter, WarningWait};
use actors::population::roster::StationActors;
use actors::warning::WarningTurnMode;
use data::assets::art::Tile;
use rooms::loader::RoomVersion;

impl Content {
    pub(in crate::production) fn begin_encounter(
        &self,
        room: RoomVersion,
        rules: &Rules,
        actors: &StationActors,
    ) -> Result<Option<WarningWait>, Fault> {
        if actors.last_ridley().is_none() || self.warning.is_none() {
            return Ok(None);
        }
        Sources {
            content: self,
            rules,
        }
        .selected(room, Some(actors), |selected, _| {
            Ok(selected.begin(actors.clone())?.waited())
        })
    }
}

#[derive(Clone, Copy)]
pub(in crate::production) struct Selected<'a> {
    pub encounter: &'a WarningEncounter<'a, Tile>,
    pub visit: Option<WarningVisit<'a, Tile>>,
}

fn selected_visit<'a>(
    selected: &'a WarningEncounter<'a, Tile>,
    art: &warning::Content,
    mode: WarningTurnMode,
    state: &State,
) -> Result<Selected<'a>, Fault> {
    let actors = &state.station.actors;
    let visit = if actors.warning().is_some()
        || matches!(actors.ridley(),Some(head) if head.phase.is_warning_ready())
    {
        Some(warning::visit(art, selected.definition(), mode, state)?)
    } else {
        None
    };
    Ok(Selected {
        encounter: selected,
        visit,
    })
}

pub(in crate::production) fn advance<R>(
    state: &State,
    sources: Sources<'_>,
    mode: WarningTurnMode,
    run: impl FnOnce(Option<Selected<'_>>) -> Result<R, Fault>,
) -> Result<R, Fault> {
    let actors = &state.station.actors;
    if actors.last_ridley().is_none() || sources.content.warning.is_none() {
        return run(None);
    }
    sources.selected(
        state.passage.room.destination(),
        Some(actors),
        |selected, art| run(Some(selected_visit(selected, art, mode, state)?)),
    )
}
