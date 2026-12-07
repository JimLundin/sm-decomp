use crate::intro::state::{BabyScript, CaretScript, EyesScript, PageScript};
use enum_map::{Enum, EnumMap};
use render::{Colour, Palette};
use types::{Pair, Px};

use crate::intro::script::Script;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Dissolve {
    IntoFight,
    OutOfFight,
    ToScene,
    ToText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DissolveSets {
    pub dims: Vec<u8>,
    pub brightens: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexedColour {
    pub index: u8,
    pub colour: Colour,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroContent {
    pub pages: EnumMap<PageScript, Script>,
    pub eyes: EnumMap<EyesScript, Script>,
    pub baby: EnumMap<BabyScript, Script>,
    pub caret: EnumMap<CaretScript, Script>,
    pub full: Palette,
    pub sets: EnumMap<Dissolve, DissolveSets>,
    pub text: Vec<u8>,
    pub caret_colours: Vec<IndexedColour>,
    pub caret_home: Pair<Px>,
}
