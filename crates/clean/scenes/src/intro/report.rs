use crate::flashback::FlashRow;
use crate::intro::state::{ColourSet, TextPlace};
use render::Palette;
use sound::MusicRequest;
use types::{Pair, Px};

use crate::intro::script::{Letter, PictureName};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ButtonSetting {
    Default,
    PlayersOwn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Equipment {
    pub missiles: u16,
    pub missile_capacity: u16,
    pub buttons: ButtonSetting,
}

impl Equipment {
    pub const LENT: Self = Self {
        missiles: 900,
        missile_capacity: 900,
        buttons: ButtonSetting::Default,
    };
    pub const RETURNED: Self = Self {
        missiles: 0,
        missile_capacity: 0,
        buttons: ButtonSetting::PlayersOwn,
    };
}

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
    Click,
    EquipmentSet(Equipment),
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
    pub fn publish_colours(&self, palette: &mut Palette, flash: Option<FlashRow>) {
        if let Some(colours) = &self.colours {
            *palette = colours.clone();
        }
        if let Some(flash) = flash {
            flash.apply_to(palette);
        }
    }

    pub fn equipment_changes(&self) -> impl Iterator<Item = Equipment> + '_ {
        self.events.iter().copied().filter_map(equipment_change)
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

const fn equipment_change(event: IntroEvent) -> Option<Equipment> {
    let IntroEvent::EquipmentSet(equipment) = event else {
        return None;
    };
    Some(equipment)
}
