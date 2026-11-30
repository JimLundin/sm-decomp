use types::light::ScreenLight;
use types::options::{
    BlockSize, DissolveCursor, Dissolving, OptionsItem, OptionsStage, SpecialItem, WayOut,
};

use crate::fade::{self, Fade};

pub const fn start(cursor: DissolveCursor) -> OptionsStage {
    OptionsStage::DissolvingOut(Dissolving {
        cursor,
        blocks: BlockSize::SMALLEST,
    })
}

pub fn darken(screen: &mut ScreenLight, dissolving: Dissolving) -> OptionsStage {
    let grown = Dissolving {
        blocks: dissolving.blocks.grown(),
        ..dissolving
    };
    match fade::darken(screen) {
        Fade::Partway => OptionsStage::DissolvingOut(grown),
        Fade::Ended => OptionsStage::DissolvingIn(grown),
    }
}

pub fn brighten(screen: &mut ScreenLight, dissolving: Dissolving) -> OptionsStage {
    match fade::brighten(screen) {
        Fade::Partway => OptionsStage::DissolvingIn(Dissolving {
            blocks: dissolving.blocks.shrunk(),
            ..dissolving
        }),
        Fade::Ended => arrival(dissolving.cursor),
    }
}

const fn arrival(cursor: DissolveCursor) -> OptionsStage {
    match cursor {
        DissolveCursor::StartGame => OptionsStage::Choosing(OptionsItem::StartGame),
        DissolveCursor::SpecialSettings => OptionsStage::Special(SpecialItem::WeaponReset),
        DissolveCursor::ControllerSettings => OptionsStage::HandedOn(WayOut::ControlsBegin),
    }
}
