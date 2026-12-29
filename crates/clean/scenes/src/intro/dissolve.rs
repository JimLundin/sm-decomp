use crate::intro::state::{
    FadeChannel, FadingColour, FadingColours, IntroPaletteSlot, IntroStage, IntroState,
};
use enum_map::EnumMap;
use render::{Colour, Palette};
use types::bounded::add_words;

use crate::intro::content::{Dissolve, IntroContent};
use crate::intro::report::{
    DiscoveryRequest, FlashbackRequest, IntroEvent, IntroReport, PictureLayout,
};

pub(crate) const DISSOLVE_FROM: u16 = 127;
const ENCOUNTER_CLOSES_FROM: u16 = 1;
const BEAT: u16 = 4;
const LEVEL: u16 = 256;
const BRIGHTEN_SPAN: u16 = 8192;
const SHOWN_LEVELS: u16 = 32;
const STEP_PER_LEVEL: u16 = 8;
const LAST_WORD: u16 = u16::MAX;

impl FadeChannel {
    const fn from_component(component: u16) -> Self {
        Self::from_words(
            component.strict_mul(LEVEL),
            component.strict_mul(STEP_PER_LEVEL),
        )
    }

    const fn shown(self) -> u16 {
        self.level().wrapping_div(LEVEL).wrapping_rem(SHOWN_LEVELS)
    }

    const fn moved(self, way: Move) -> Self {
        let level = self.level();
        let step = self.step();
        let moved = match way {
            Move::Dim => match level.checked_sub(step) {
                Some(left) => left,
                None => LAST_WORD.strict_sub(step.strict_sub(level).strict_sub(1)),
            },
            Move::Brighten => add_words(level, step)
                .value
                .get()
                .wrapping_rem(BRIGHTEN_SPAN),
        };
        self.with_level(moved)
    }
}

impl FadingColour {
    const fn blacken(&mut self) {
        self.red = self.red.with_level(0);
        self.green = self.green.with_level(0);
        self.blue = self.blue.with_level(0);
    }

    const fn move_levels(&mut self, way: Move) {
        self.red = self.red.moved(way);
        self.green = self.green.moved(way);
        self.blue = self.blue.moved(way);
    }

    const fn shown(self) -> Colour {
        Colour::from_channels([self.red.shown(), self.green.shown(), self.blue.shown()])
    }

    const fn at_full(full: Colour) -> Self {
        let [red, green, blue] = full.channels();
        Self {
            red: FadeChannel::from_component(red),
            green: FadeChannel::from_component(green),
            blue: FadeChannel::from_component(blue),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Crossing {
    IntoFight,
    OutOfFight,
    IntoDiscovery,
    OutOfDiscovery,
    IntoDelivery,
    OutOfDelivery,
    ToScene,
    ToText,
}

impl Crossing {
    #[must_use]
    pub(crate) const fn at(stage: IntroStage) -> Option<Self> {
        match stage {
            IntroStage::IntoFight => Some(Self::IntoFight),
            IntroStage::OutOfFight => Some(Self::OutOfFight),
            IntroStage::IntoDiscovery => Some(Self::IntoDiscovery),
            IntroStage::OutOfDiscovery => Some(Self::OutOfDiscovery),
            IntroStage::IntoDelivery => Some(Self::IntoDelivery),
            IntroStage::OutOfDelivery => Some(Self::OutOfDelivery),
            IntroStage::ToScene => Some(Self::ToScene),
            IntroStage::ToText => Some(Self::ToText),
            IntroStage::Begins
            | IntroStage::OpeningLoads
            | IntroStage::OpeningBrightens
            | IntroStage::OpeningPause
            | IntroStage::FirstTune
            | IntroStage::SecondTuneLoads
            | IntroStage::SecondTune
            | IntroStage::OpeningDarkens
            | IntroStage::PageOneMadeReady
            | IntroStage::PageOneLoads
            | IntroStage::PageOneBrightens
            | IntroStage::PageOneWaits
            | IntroStage::Fight
            | IntroStage::PageTwoPending
            | IntroStage::PageTwoWaits
            | IntroStage::Discovery
            | IntroStage::PageThreePending
            | IntroStage::PageThreeWaits
            | IntroStage::Delivery
            | IntroStage::PageFourPending
            | IntroStage::PageFourWaits
            | IntroStage::Scene
            | IntroStage::ToPageFive
            | IntroStage::Text
            | IntroStage::WaitingForPress
            | IntroStage::FadingOut
            | IntroStage::Done => None,
        }
    }

    #[must_use]
    pub(crate) const fn stage(self) -> IntroStage {
        match self {
            Self::IntoFight => IntroStage::IntoFight,
            Self::OutOfFight => IntroStage::OutOfFight,
            Self::IntoDiscovery => IntroStage::IntoDiscovery,
            Self::OutOfDiscovery => IntroStage::OutOfDiscovery,
            Self::IntoDelivery => IntroStage::IntoDelivery,
            Self::OutOfDelivery => IntroStage::OutOfDelivery,
            Self::ToScene => IntroStage::ToScene,
            Self::ToText => IntroStage::ToText,
        }
    }

    #[must_use]
    pub(crate) const fn sets(self) -> Dissolve {
        match self {
            Self::IntoFight | Self::IntoDiscovery => Dissolve::IntoFight,
            Self::OutOfFight | Self::OutOfDiscovery => Dissolve::OutOfFight,
            Self::IntoDelivery | Self::ToScene => Dissolve::ToScene,
            Self::OutOfDelivery | Self::ToText => Dissolve::ToText,
        }
    }

    const fn settles_on(self) -> IntroStage {
        match self {
            Self::IntoFight => IntroStage::Fight,
            Self::IntoDiscovery => IntroStage::Discovery,
            Self::IntoDelivery => IntroStage::Delivery,
            Self::ToScene => IntroStage::Scene,
            Self::OutOfFight | Self::OutOfDiscovery | Self::OutOfDelivery | Self::ToText => {
                IntroStage::Text
            }
        }
    }

    const fn closes_encounter(self) -> Option<IntroEvent> {
        match self {
            Self::OutOfFight => Some(IntroEvent::Flashback(
                FlashbackRequest::HideFightSamusAndShots,
            )),
            Self::OutOfDiscovery => Some(IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery)),
            Self::IntoFight
            | Self::IntoDiscovery
            | Self::IntoDelivery
            | Self::OutOfDelivery
            | Self::ToScene
            | Self::ToText => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    Dim,
    Brighten,
}

const fn order(dissolve: Dissolve) -> [Move; 2] {
    match dissolve {
        Dissolve::ToScene | Dissolve::IntoFight => [Move::Dim, Move::Brighten],
        Dissolve::ToText | Dissolve::OutOfFight => [Move::Brighten, Move::Dim],
    }
}

impl IntroState {
    pub(crate) fn dissolve_begins(
        &mut self,
        content: &IntroContent,
        black: &[IntroPaletteSlot],
        report: &mut IntroReport,
    ) {
        let Palette(full) = content.full;
        self.colours = FadingColours(EnumMap::from_array(full.map(FadingColour::at_full)));
        for &IntroPaletteSlot(index) in black {
            self.colours.colour_mut(index).blacken();
        }
        report.show_colours(shown(&self.colours));
        self.dissolve = DISSOLVE_FROM;
    }

    pub(crate) fn dissolve_frame(
        &mut self,
        crossing: Crossing,
        content: &IntroContent,
        report: &mut IntroReport,
    ) {
        let count = self.dissolve;
        self.dissolve = count.wrapping_sub(1);
        if count == ENCOUNTER_CLOSES_FROM
            && let Some(request) = crossing.closes_encounter()
        {
            report.events.push(request);
        }
        if count == 0 {
            self.dissolve_settles(crossing, content, report);
        }
        if count != 0 && is_dissolve_beat(count) {
            report.show_colours(self.dissolve_beat(crossing, content));
        }
    }

    fn dissolve_settles(
        &mut self,
        crossing: Crossing,
        content: &IntroContent,
        report: &mut IntroReport,
    ) {
        let mut colours = self.dissolve_beat(crossing, content);
        self.stage = crossing.settles_on();
        dissolve_ends(crossing, content, &mut report.events, &mut colours);
        report.show_colours(colours);
    }

    fn dissolve_beat(&mut self, crossing: Crossing, content: &IntroContent) -> Palette {
        let dissolve = crossing.sets();
        let sets = &content.sets[dissolve];
        for way in order(dissolve) {
            let members = match way {
                Move::Dim => &sets.dims,
                Move::Brighten => &sets.brightens,
            };
            self.colours.move_members(members, way);
        }
        shown(&self.colours)
    }
}

#[must_use]
pub(crate) const fn is_dissolve_beat(count: u16) -> bool {
    count.wrapping_rem(BEAT) == 0
}

impl FadingColours {
    fn move_members(&mut self, members: &[IntroPaletteSlot], way: Move) {
        for &IntroPaletteSlot(index) in members {
            self.colour_mut(index).move_levels(way);
        }
    }
}

fn dissolve_ends(
    crossing: Crossing,
    content: &IntroContent,
    events: &mut Vec<IntroEvent>,
    colours: &mut Palette,
) {
    match crossing {
        Crossing::IntoFight => events.extend([
            IntroEvent::TextCleared,
            IntroEvent::Layout(PictureLayout::PlainFight),
            IntroEvent::FlashingLightsBegin,
        ]),
        Crossing::IntoDiscovery | Crossing::IntoDelivery | Crossing::ToScene => events.extend([
            IntroEvent::TextCleared,
            IntroEvent::Layout(PictureLayout::PlainScene),
        ]),
        Crossing::OutOfFight
        | Crossing::OutOfDiscovery
        | Crossing::OutOfDelivery
        | Crossing::ToText => {
            events.push(IntroEvent::Layout(PictureLayout::PlainText));
        }
    }
    if matches!(crossing, Crossing::OutOfDelivery | Crossing::ToText) {
        caret_colours_shown(content, colours);
    }
}

fn caret_colours_shown(content: &IntroContent, shown: &mut Palette) {
    for caret in &content.caret_colours {
        shown.lay_from(usize::from(caret.index), &[caret.colour]);
    }
}

fn shown(FadingColours(colours): &FadingColours) -> Palette {
    Palette(colours.as_array().map(FadingColour::shown))
}
