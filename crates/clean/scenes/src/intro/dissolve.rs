use crate::intro::state::{FadingColour, FadingColours, IntroStage, IntroState};
use render::{Colour, Palette};

use crate::intro::content::{Dissolve, IntroContent};
use crate::intro::report::{
    DiscoveryRequest, FlashbackRequest, IntroEvent, IntroReport, PictureLayout,
};

pub const DISSOLVE_FROM: u16 = 127;
const ENCOUNTER_CLOSES_FROM: u16 = 1;
const BEAT: u16 = 4;
const LEVEL: u16 = 256;
const BRIGHTEN_SPAN: u16 = 8192;
const SHOWN_LEVELS: u16 = 32;
const STEP_PER_LEVEL: u16 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Crossing {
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
    pub const fn stage(self) -> IntroStage {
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
    pub const fn sets(self) -> Dissolve {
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

pub fn dissolve_begins(
    state: &mut IntroState,
    content: &IntroContent,
    black: &[u8],
    report: &mut IntroReport,
) {
    state.colours = FadingColours(content.full.0.map(at_full));
    for &index in black {
        if let Some(colour) = state.colours.colour_mut(index) {
            colour.levels = FadingColour::STILL_BLACK.levels;
        }
    }
    report.colours = Some(shown(&state.colours));
    state.dissolve = DISSOLVE_FROM;
}

#[must_use]
pub const fn on_beat(count: u16) -> bool {
    count.wrapping_rem(BEAT) == 0
}

pub fn dissolve_frame(
    state: &mut IntroState,
    crossing: Crossing,
    content: &IntroContent,
    report: &mut IntroReport,
) {
    let count = state.dissolve;
    state.dissolve = count.wrapping_sub(1);
    if count == ENCOUNTER_CLOSES_FROM
        && let Some(request) = crossing.closes_encounter()
    {
        report.events.push(request);
    }
    if !on_beat(count) {
        return;
    }
    let dissolve = crossing.sets();
    let sets = &content.sets[dissolve];
    for way in order(dissolve) {
        let members = match way {
            Move::Dim => &sets.dims,
            Move::Brighten => &sets.brightens,
        };
        for &index in members {
            if let Some(colour) = state.colours.colour_mut(index) {
                *colour = moved(*colour, way);
            }
        }
    }
    let mut shown = shown(&state.colours);
    if count == 0 {
        dissolve_ends(state, crossing, content, &mut shown, report);
    }
    report.colours = Some(shown);
}

fn moved(colour: FadingColour, way: Move) -> FadingColour {
    let mut levels = colour.levels;
    for (level, step) in levels.iter_mut().zip(colour.steps) {
        *level = match way {
            Move::Dim => level.wrapping_sub(step),
            Move::Brighten => level.wrapping_add(step).wrapping_rem(BRIGHTEN_SPAN),
        };
    }
    FadingColour { levels, ..colour }
}

fn dissolve_ends(
    state: &mut IntroState,
    crossing: Crossing,
    content: &IntroContent,
    shown: &mut Palette,
    report: &mut IntroReport,
) {
    state.stage = crossing.settles_on();
    match crossing {
        Crossing::IntoFight => report.events.extend([
            IntroEvent::TextCleared,
            IntroEvent::Layout(PictureLayout::PlainFight),
            IntroEvent::FlashingLightsBegin,
        ]),
        Crossing::IntoDiscovery | Crossing::IntoDelivery | Crossing::ToScene => {
            report.events.extend([
                IntroEvent::TextCleared,
                IntroEvent::Layout(PictureLayout::PlainScene),
            ]);
        }
        Crossing::OutOfFight | Crossing::OutOfDiscovery => report
            .events
            .push(IntroEvent::Layout(PictureLayout::PlainText)),
        Crossing::OutOfDelivery | Crossing::ToText => {
            report
                .events
                .push(IntroEvent::Layout(PictureLayout::PlainText));
            caret_colours_shown(content, shown);
        }
    }
}

fn caret_colours_shown(content: &IntroContent, shown: &mut Palette) {
    for caret in &content.caret_colours {
        if let Some(colour) = shown.0.get_mut(usize::from(caret.index)) {
            *colour = caret.colour;
        }
    }
}

fn shown(colours: &FadingColours) -> Palette {
    Palette(colours.0.map(|colour| {
        Colour::from_channels(
            colour
                .levels
                .map(|level| level.wrapping_div(LEVEL).wrapping_rem(SHOWN_LEVELS)),
        )
    }))
}

fn at_full(full: Colour) -> FadingColour {
    let channels = full.channels();
    FadingColour {
        levels: channels.map(|channel| channel.wrapping_mul(LEVEL)),
        steps: channels.map(|channel| channel.wrapping_mul(STEP_PER_LEVEL)),
    }
}
