#![cfg(not(doctest))]
#![expect(
    clippy::doc_markdown,
    reason = "docs name a spec entry as the spec writes it, Spec: Name, keeping backticks for Rust items"
)]

mod countdown;
mod events;
mod figures;
mod grid;
mod her_control;
mod inputs;
mod item;
mod layout;
mod map;
mod mini_map;
mod new_file;
mod pictures;
mod rules;
mod selection;
mod state;
mod status_bar;
mod step;
mod tile;

pub use countdown::{
    BegunCountdown, Countdown, CountdownAge, CountdownAnswer, CountdownExpiry, CountdownInputs,
    CountdownPicture, CountdownPlace, CountdownRuns, FinishedFrames, PassageDraws, PicturePlace,
    StartTime, TimeLeft, UnsupportedFrame,
};
pub use events::HudEvent;
pub use figures::{
    COUNTDOWN_COLOURS, CountdownFigures, Digit, Figure, FigurePieces, PlacedFigure, SpriteColourSet,
};
pub use grid::{Grid, Place};
pub use her_control::{Facing, MovedBy};
pub use inputs::{
    Ammunition, CancelButton, Controls, Dropped, Energy, Equipped, FrameCount, FrameInputs,
    MiniMapInputs, Mute, NewArea, OutOfPlayInputs, Reserve, ReserveMode, Room, SelectButton,
    Status, Stock, StockAtStart,
};
pub use item::{Ammo, SelectableItem};
pub use map::{HerMap, MapCellSet, MapPictures};
pub use mini_map::{OpeningPreview, PreviewCell};
pub use new_file::{NewFileHud, OpeningFrame, UpperRow};
pub use pictures::{HudPictures, Icons};
pub use rules::{Alternation, Boss, Rules};
pub use state::{HudState, MiniMapPower, Selection, Shown};
pub use step::FrameOutputs;
pub use tile::{ColourSet, HudGrid, Tile};
pub use types::sprite_budget::{Draw, Pieces};
pub use types::{Flip, Look, Pair, Picture, Screen};
