pub use types::{Action, Aim, Body, Facing, Gun, LandedFrom, Legs, Pose, Turn};

#[must_use]
pub fn shown_as(pose: Pose) -> Pose {
    let turning = matches!(pose.action, Action::Turning(_));
    let in_the_air = matches!(pose.action, Action::Turning(Turn::Jump | Turn::Fall));
    let aim = match pose.aim {
        Aim::DownForward if in_the_air => Aim::Down,
        Aim::Down if turning && pose.body == Body::Crouched => Aim::DownForward,
        Aim::Down | Aim::DownForward | Aim::Forward | Aim::Up | Aim::UpForward => pose.aim,
    };
    Pose { aim, ..pose }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpinSprite {
    Plain,
    SpaceJump,
    ScrewAttack,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Suit {
    First,
    VariaOrGravity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dress {
    pub spin: SpinSprite,
    pub suit: Suit,
}

impl From<types::Sprite> for Dress {
    fn from(sprite: types::Sprite) -> Self {
        use types::Sprite;
        let spin = match sprite {
            Sprite::Plain | Sprite::OtherSuit => SpinSprite::Plain,
            Sprite::SpaceJump => SpinSprite::SpaceJump,
            Sprite::ScrewAttack => SpinSprite::ScrewAttack,
        };
        let suit = if sprite == Sprite::OtherSuit {
            Suit::VariaOrGravity
        } else {
            Suit::First
        };
        Self { spin, suit }
    }
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Worn {
    Always,
    Spin(SpinSprite),
    Suit(Suit),
}

impl Worn {
    #[must_use]
    pub fn holds(self, dress: Dress) -> bool {
        match self {
            Self::Always => true,
            Self::Spin(spin) => spin == dress.spin,
            Self::Suit(suit) => suit == dress.suit,
        }
    }
}
