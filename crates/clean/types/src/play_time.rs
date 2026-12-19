use crate::bounded::Bounded;

const LAST_HOUR: u16 = 99;
const LAST_SUBDIVISION: u16 = 59;

macro_rules! play_time_part {
    ($part:ident, $max:ident, $doc:literal) => {
        bounded_quantity! {
            #[doc = $doc]
            pub struct $part(Bounded<u8, 0, $max>) as u8;
        }

        impl $part {
            pub const ZERO: Self = Self(Bounded::LOWEST);
            pub const MAX: Self = Self(Bounded::HIGHEST);
        }
    };
}

play_time_part!(
    PlayHours,
    LAST_HOUR,
    "Spec: `PlayTimeAdvance`. Whole hours, 0 through 99."
);
play_time_part!(
    PlayMinutes,
    LAST_SUBDIVISION,
    "Spec: `PlayTimeAdvance`. Minutes within the hour, 0 through 59."
);
play_time_part!(
    PlaySeconds,
    LAST_SUBDIVISION,
    "Spec: `PlayTimeAdvance`. Seconds within the minute, 0 through 59."
);
play_time_part!(
    PlayFrames,
    LAST_SUBDIVISION,
    "Spec: `PlayTimeAdvance`. Clock frames within the second, 0 through 59."
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayTime {
    pub hours: PlayHours,
    pub minutes: PlayMinutes,
    pub seconds: PlaySeconds,
    pub frames: PlayFrames,
}
