use core::num::Wrapping;

use enum_map::EnumMap;
use render::light::{FadeCount, ScreenLight};
use render::{Colour, PALETTE_SLOTS, Palette};
use scenes::intro::state::{
    Caret, CaretScript, ClickTurn, FadingColours, FightVisibility, Glows, IntroRoom, IntroStage,
    IntroState, Pan, ScriptPlace, StageWait,
};
use scenes::intro::{
    AdvancePress, CutPermissions, DissolveSets, IntroContent, IntroCut, IntroTiming, IntroWork,
    Script,
};
use sound::{MusicHeard, MusicReply, MusicWaiting};
use types::program::Program;
use types::{Pair, Parity, Px};

const CARET_HOME: Pair<Px> = Pair {
    x: Wrapping(8),
    y: Wrapping(16),
};

fn empty_script<Key>(_: Key) -> Script {
    Program(Vec::new())
}

pub(crate) fn empty_content() -> IntroContent {
    IntroContent {
        pages: EnumMap::from_fn(empty_script),
        eyes: EnumMap::from_fn(empty_script),
        baby: EnumMap::from_fn(empty_script),
        caret: EnumMap::from_fn(empty_script),
        full: Palette([Colour::BLACK; PALETTE_SLOTS]),
        sets: EnumMap::from_fn(|_| DissolveSets {
            dims: Vec::new(),
            brightens: Vec::new(),
        }),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: CARET_HOME,
    }
}

fn at_discovery_return(dissolve: u16) -> IntroState {
    IntroState {
        stage: IntroStage::OutOfDiscovery,
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve,
        pan: Pan::AT_REST,
        height: 0,
        fight: FightVisibility::InFront,
        baby: None,
        page: None,
        eyes: None,
        caret: Some(Caret {
            place: CARET_HOME,
            script: ScriptPlace::start(CaretScript::Steady),
        }),
        glows: Glows::none(),
        click: ClickTurn::Off,
        brightness: ScreenLight::FULL,
        fade: FadeCount::ZERO,
    }
}

pub(crate) fn returning_from_discovery(dissolve: u16) -> IntroTiming<()> {
    IntroTiming {
        scene: at_discovery_return(dissolve),
        room: Some(IntroRoom::Discovery),
        work: IntroWork::AtRest,
    }
}

pub(crate) const fn discovery_cut() -> IntroCut {
    IntroCut {
        permissions: CutPermissions::ALL,
        pressed: AdvancePress::None,
        music: MusicReply {
            waiting: MusicWaiting::Ready,
            set: None,
            track: MusicHeard::Silence,
        },
        frame_count: Parity::Even,
    }
}
