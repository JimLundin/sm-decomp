use crate::options::stage::{
    BlockSize, DissolveCursor, Dissolving, OptionsItem, OptionsStage, SpecialItem, WayOut,
};
use render::light::{Progress, ScreenLight};

use crate::options::fade;

pub(crate) const fn start(cursor: DissolveCursor) -> OptionsStage {
    OptionsStage::DissolvingOut(Dissolving {
        cursor,
        blocks: BlockSize::SMALLEST,
    })
}

pub(crate) const fn darken(screen: &mut ScreenLight, dissolving: Dissolving) -> OptionsStage {
    let grown = Dissolving {
        blocks: dissolving.blocks.grown(),
        ..dissolving
    };
    match fade::frame(screen, fade::DARKENS) {
        Progress::Going => OptionsStage::DissolvingOut(grown),
        Progress::Done => OptionsStage::DissolvingIn(grown),
    }
}

pub(crate) const fn brighten(screen: &mut ScreenLight, dissolving: Dissolving) -> OptionsStage {
    match fade::frame(screen, fade::BRIGHTENS) {
        Progress::Going => OptionsStage::DissolvingIn(Dissolving {
            blocks: dissolving.blocks.shrunk(),
            ..dissolving
        }),
        Progress::Done => arrival(dissolving.cursor),
    }
}

const fn arrival(cursor: DissolveCursor) -> OptionsStage {
    match cursor {
        DissolveCursor::StartGame => OptionsStage::Choosing(OptionsItem::StartGame),
        DissolveCursor::SpecialSettings => OptionsStage::Special(SpecialItem::WeaponReset),
        DissolveCursor::ControllerSettings => OptionsStage::HandedOn(WayOut::ControlsBegin),
    }
}
