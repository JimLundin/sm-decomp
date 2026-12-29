use crate::flashback::FlashRow;
use crate::intro::state::{ColourSet, TextPlace};
use player::intro_entry::state::{ControlMapChoice, EquipmentChange};
use render::Palette;
use sound::{EffectOffer, MusicRequest};
use types::supplies::Stock;
use types::{Pair, Px};

use crate::intro::script::{Letter, PictureName};

pub const LENT_EQUIPMENT: EquipmentChange = EquipmentChange {
    missiles: Stock {
        count: 900,
        capacity: 900,
    },
    map: ControlMapChoice::Default,
};

pub const RETURNED_EQUIPMENT: EquipmentChange = EquipmentChange {
    missiles: Stock::EMPTY,
    map: ControlMapChoice::PlayersOwn,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FlashbackRequest {
    StartZebesFight,
    HideFightSamusAndShots,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DiscoveryRequest {
    StartDiscovery,
    FinishDiscovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ScenePicture {
    Discovery,
    Delivery,
    Examination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PictureLayout {
    SplitBlend,
    PlainFight,
    PlainScene,
    PlainText,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TextTiles {
    Paused,
    Resumed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum IntroEvent {
    TextCleared,
    Effect(EffectOffer),
    EquipmentSet(EquipmentChange),
    Flashback(FlashbackRequest),
    Discovery(DiscoveryRequest),
    PictureSelected(ScenePicture),
    FlashingLightsBegin,
    Layout(PictureLayout),
    TextUpdates(TextTiles),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShownPicture {
    pub picture: PictureName,
    pub place: Pair<Px>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Recoloured {
    pub at: TextPlace,
    pub set: ColourSet,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct IntroReport {
    pub colours: Option<Palette>,
    pub typed: Option<Letter>,
    pub recoloured: Vec<Recoloured>,
    pub eyes: Option<PictureName>,
    pub baby: Option<ShownPicture>,
    pub caret: Option<ShownPicture>,
    pub events: Vec<IntroEvent>,
    pub music: Vec<MusicRequest>,
}

impl IntroReport {
    pub(crate) const fn show_colours(&mut self, colours: Palette) {
        self.colours = Some(colours);
    }

    pub(crate) const fn type_letter(&mut self, letter: Letter) {
        self.typed = Some(letter);
    }

    pub fn publish_colours(&self, palette: &mut Palette, flash: Option<FlashRow>) {
        if let Some(colours) = &self.colours {
            palette.clone_from(colours);
        }
        if let Some(visible) = flash {
            visible.apply_to(palette);
        }
    }

    #[must_use]
    pub fn equipment_changes(&self) -> Vec<EquipmentChange> {
        self.events
            .iter()
            .copied()
            .filter_map(equipment_change)
            .collect()
    }

    #[must_use]
    pub const fn empty() -> Self {
        Self {
            colours: None,
            typed: None,
            recoloured: Vec::new(),
            eyes: None,
            baby: None,
            caret: None,
            events: Vec::new(),
            music: Vec::new(),
        }
    }
}

const fn equipment_change(event: IntroEvent) -> Option<EquipmentChange> {
    let IntroEvent::EquipmentSet(equipment) = event else {
        return None;
    };
    Some(equipment)
}
