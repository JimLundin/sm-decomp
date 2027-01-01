mod figure;
mod frame;
mod look;
mod order;
mod plane;
mod request;

pub use figure::{SpriteFigure, SpritePiece};
pub use frame::{
    SpriteContribution, SpriteContributionRefused, SpriteFrame, SpriteFrameInputs,
    SpritePieceIndex, SpritePlacedPiece, SpriteRequestIndex, SpriteRequestOutcome, contribution,
    contribution_raw, frame,
};
pub use look::{
    SpriteArtBase, SpriteColours, SpriteLook, SpritePicture, SpritePriority, SpriteSize,
};
pub use order::{SpriteActorDepth, SpriteFrameOrder, SpriteLayer, SpriteRank};
pub use plane::{PlanePosition, SpriteDecodedPlace};
pub use request::{SpriteClip, SpriteDrawRequest, SpriteSpan, SpriteWindow};

mod table;
pub use table::{
    SpriteEntry, SpriteHalf, SpritePublication, SpriteReplacement, SpriteSetting, SpriteSettings,
    SpriteTable, SpriteTableError,
};
