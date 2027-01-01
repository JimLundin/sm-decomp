use core::ops::Range;

use crate::state::video::VramWord;

#[derive(Clone, Copy)]
pub(crate) enum VideoLayout {
    Room(RoomTarget),
    RidleyWarning(WarningTarget),
    LandingLoad(LandingTarget),
    Zebes(ZebesTarget),
    Station(StationTarget),
    RidleyRibs(Half),
}

#[derive(Clone, Copy)]
pub(crate) enum RoomTarget {
    Tileset,
    Bg1Map,
    OverlayMap,
    StandardBg3,
    SpritePage,
    ShaftPlatform,
    ShaftOverlay,
    EnemySheet,
    BeamTiles,
    SamusTop(Half),
    SamusBottom(Half),
}

#[derive(Clone, Copy)]
pub(crate) enum Half {
    First,
    Second,
}

#[derive(Clone, Copy)]
pub(crate) enum WarningTarget {
    Map,
    Tiles,
}

#[derive(Clone, Copy)]
pub(crate) enum LandingTarget {
    HudPage,
    SpritePage,
}

#[derive(Clone, Copy)]
pub(crate) enum ZebesTarget {
    FlatMap,
    Tiles,
}

#[derive(Clone, Copy)]
pub(crate) enum StationTarget {
    UpperMap,
    LowerMap,
    Label,
    SpritePage,
}

pub(crate) const fn place(layout: VideoLayout) -> VramWord {
    use VideoLayout::{LandingLoad, RidleyRibs, RidleyWarning, Room, Station, Zebes};

    VramWord(match layout {
        Room(RoomTarget::Tileset) | Station(StationTarget::UpperMap) => 0,
        Room(RoomTarget::Bg1Map) | RidleyWarning(WarningTarget::Map) => 0x5000,
        Room(RoomTarget::OverlayMap) => 0x5800,
        Room(RoomTarget::SpritePage | RoomTarget::SamusTop(Half::First))
        | RidleyWarning(WarningTarget::Tiles)
        | LandingLoad(LandingTarget::SpritePage)
        | Zebes(ZebesTarget::Tiles)
        | Station(StationTarget::SpritePage) => 0x6000,
        Room(RoomTarget::ShaftPlatform) => 0x060e,
        Room(RoomTarget::ShaftOverlay) => 0x7000,
        Room(RoomTarget::EnemySheet) => 0x6c00,
        Room(RoomTarget::BeamTiles) => 0x6300,
        Room(RoomTarget::StandardBg3) | LandingLoad(LandingTarget::HudPage) => 0x4000,
        Zebes(ZebesTarget::FlatMap) | Station(StationTarget::Label) => 0x5c00,
        Station(StationTarget::LowerMap) => 0x0300,
        Room(RoomTarget::SamusTop(Half::Second)) => 0x6100,
        Room(RoomTarget::SamusBottom(Half::First)) => 0x6080,
        Room(RoomTarget::SamusBottom(Half::Second)) => 0x6180,
        RidleyRibs(Half::First) => 0x7220,
        RidleyRibs(Half::Second) => 0x7320,
    })
}

pub(crate) fn index(layout: VideoLayout) -> usize {
    let VramWord(word) = place(layout);
    usize::from(word)
}

#[derive(Clone, Copy)]
pub(crate) enum RoomRegion {
    ShaftBg2Staging,
    StandardBg3,
    OpeningHud,
    ShaftOverlay,
    EffectsPreparation,
    EffectsTransfer,
    ShaftBackground,
}

pub(crate) fn room_region(region: RoomRegion) -> Range<usize> {
    match region {
        RoomRegion::ShaftBg2Staging => 0x0800..0x0c00,
        RoomRegion::StandardBg3 => index(VideoLayout::Room(RoomTarget::StandardBg3))..0x4800,
        RoomRegion::OpeningHud => 0x5800..0x5880,
        RoomRegion::ShaftOverlay => {
            let start = index(VideoLayout::Room(RoomTarget::ShaftOverlay));
            start..start.strict_add(data::assets::shaft::OVERLAY_TILES * super::art::TILE_WORDS)
        }
        RoomRegion::EffectsPreparation => 0x5880..0x6000,
        RoomRegion::EffectsTransfer => 0x6000 - data::assets::shaft::EFFECT_CELLS..0x6000,
        RoomRegion::ShaftBackground => 0x4800..0x5000,
    }
}

pub(crate) struct StripTargets {
    pub first: VramWord,
    pub second: VramWord,
}

pub(crate) const SAMUS_TOP: StripTargets = StripTargets {
    first: place(VideoLayout::Room(RoomTarget::SamusTop(Half::First))),
    second: place(VideoLayout::Room(RoomTarget::SamusTop(Half::Second))),
};
pub(crate) const SAMUS_BOTTOM: StripTargets = StripTargets {
    first: place(VideoLayout::Room(RoomTarget::SamusBottom(Half::First))),
    second: place(VideoLayout::Room(RoomTarget::SamusBottom(Half::Second))),
};
pub(crate) const RIDLEY_RIBS: [VramWord; 2] = [
    place(VideoLayout::RidleyRibs(Half::First)),
    place(VideoLayout::RidleyRibs(Half::Second)),
];
