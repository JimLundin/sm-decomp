#![cfg(not(doctest))]

mod baby;
mod content;
mod delivery;
mod discovery;
mod dissolve;
mod fade;
mod flashback;
mod frame;
pub mod intro;
mod language;
mod music;
mod opening;
mod page_one;
mod pages;
mod passage;
mod report;
mod rules;
mod scene;
mod script;

pub use content::{Dissolve, DissolveSets, IndexedColour, IntroContent};
pub use discovery::DiscoveryReply;
pub use flashback::FightReply;
pub use frame::{FrameAwaitingReply, FrameInputs, RoomTurnAwaited, begin_frame, step};
pub use language::{Language, Unsupported, plays};
pub use music::{MusicRequest, TrackReply, Tune};
pub use report::{
    ButtonSetting, DiscoveryRequest, Equipment, FlashbackRequest, IntroEvent, PictureLayout,
    Recoloured, Report, ScenePicture, ShownPicture, TextTiles,
};
pub use rules::Rules;
pub use script::{IntroPictures, Letter, PictureName, Script, Shows, Signal, Step};
