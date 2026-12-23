use crate::options::stage::{
    BlockSize, DissolveCursor, Dissolving, OptionsItem, OptionsStage, SpecialItem, WayOut,
};
use crate::options::state::OptionsState;
use render::light::Progress;

use crate::options::fade;

pub(crate) const fn start(cursor: DissolveCursor) -> OptionsStage {
    OptionsStage::DissolvingOut(Dissolving {
        cursor,
        blocks: BlockSize::SMALLEST,
    })
}

pub(crate) const fn darken(state: OptionsState, dissolving: Dissolving) -> OptionsState {
    let grown = Dissolving {
        blocks: dissolving.blocks.grown(),
        ..dissolving
    };
    let faded = fade::frame(state.screen, fade::DARKENS);
    OptionsState {
        screen: faded.light,
        stage: match faded.progress {
            Progress::Going => OptionsStage::DissolvingOut(grown),
            Progress::Done => OptionsStage::DissolvingIn(grown),
        },
        ..state
    }
}

pub(crate) const fn brighten(state: OptionsState, dissolving: Dissolving) -> OptionsState {
    let faded = fade::frame(state.screen, fade::BRIGHTENS);
    OptionsState {
        screen: faded.light,
        stage: match faded.progress {
            Progress::Going => OptionsStage::DissolvingIn(Dissolving {
                blocks: dissolving.blocks.shrunk(),
                ..dissolving
            }),
            Progress::Done => arrival(dissolving.cursor),
        },
        ..state
    }
}

const fn arrival(cursor: DissolveCursor) -> OptionsStage {
    match cursor {
        DissolveCursor::StartGame => OptionsStage::Choosing(OptionsItem::StartGame),
        DissolveCursor::SpecialSettings => OptionsStage::Special(SpecialItem::WeaponReset),
        DissolveCursor::ControllerSettings => OptionsStage::HandedOn(WayOut::ControlsBegin),
    }
}
