//! What the HUD reads in a frame of play.
//!
//! A scene that runs the status bar holds these values as they are, so each is plain data that
//! owns its fields and saves and loads as it is.

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::Pair;
use crate::cut::FinishedFrames;

/// The most missiles she may have or hold.
const MOST_MISSILES: u16 = 999;

/// The most super missiles, or power bombs, she may have or hold.
const MOST_OF_OTHER_AMMO: u16 = 99;

/// The last whole minute a countdown may start at.
const LAST_START_MINUTE: u8 = 99;

/// The last second a countdown's start may hold.
const LAST_START_SECOND: u8 = 59;

/// The HUD's frame count: 8 bits, wrapping from 255 to 0, and restarted at a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudFrames(pub u8);

impl HudFrames {
    /// The count one frame on, wrapping from 255 to 0.
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

/// Energy: what she has now, and the most she can hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Energy {
    /// What she has now.
    pub now: u16,
    /// The most she can hold.
    pub capacity: u16,
}

/// How her reserve tanks give out their energy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReserveMode {
    /// The reserves refill her energy by themselves.
    Auto,
    /// The player draws on the reserves.
    Manual,
}

/// Her reserve tanks: the energy they hold and how they give it out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reserve {
    /// The energy they hold, and the most they can hold.
    pub energy: Energy,
    /// How they give it out.
    pub mode: ReserveMode,
}

/// A kind of ammunition, in the HUD's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum Ammo {
    /// Missiles.
    Missiles,
    /// Super missiles.
    SuperMissiles,
    /// Power bombs.
    PowerBombs,
}

impl Ammo {
    /// The most of this ammunition she may have or hold: 999 missiles, or 99 of either other.
    const fn most(self) -> u16 {
        match self {
            Self::Missiles => MOST_MISSILES,
            Self::SuperMissiles | Self::PowerBombs => MOST_OF_OTHER_AMMO,
        }
    }
}

/// An item the HUD can have selected: an ammunition, the grapple beam or the x-ray scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum SelectableItem {
    /// An ammunition.
    Ammo(Ammo),
    /// The grapple beam.
    GrappleBeam,
    /// The x-ray scope.
    XRayScope,
}

/// One ammunition's stock: how many she has, and the most she can hold. None of either by
/// default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stock {
    /// How many she has.
    pub count: u16,
    /// The most she can hold.
    pub capacity: u16,
}

/// Her stock of each ammunition, each count and capacity at most 999 missiles or 99 of either
/// other ammunition.
///
/// It loads as its map of stocks, and a stock past its bounds is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EnumMap<Ammo, Stock>", into = "EnumMap<Ammo, Stock>")]
pub struct Ammunition(EnumMap<Ammo, Stock>);

impl Ammunition {
    /// These stocks, if each count and capacity is at most 999 missiles or 99 of either other
    /// ammunition.
    #[must_use]
    pub fn new(stocks: EnumMap<Ammo, Stock>) -> Option<Self> {
        stocks
            .iter()
            .all(|(ammo, stock)| stock.count <= ammo.most() && stock.capacity <= ammo.most())
            .then_some(Self(stocks))
    }

    /// The stock of `ammo`.
    #[must_use]
    pub fn of(&self, ammo: Ammo) -> &Stock {
        &self.0[ammo]
    }

    /// Each ammunition with its stock, in the HUD's order: missiles, super missiles, power bombs.
    pub fn stocks(&self) -> impl Iterator<Item = (Ammo, &Stock)> {
        self.0.iter()
    }
}

impl TryFrom<EnumMap<Ammo, Stock>> for Ammunition {
    type Error = &'static str;

    fn try_from(stocks: EnumMap<Ammo, Stock>) -> Result<Self, Self::Error> {
        Self::new(stocks).ok_or("a stock holds at most 999 missiles or 99 of another ammunition")
    }
}

impl From<Ammunition> for EnumMap<Ammo, Stock> {
    fn from(ammunition: Ammunition) -> Self {
        ammunition.0
    }
}

/// Her status as the HUD shows it: energy, reserves and ammunition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// Her energy.
    pub energy: Energy,
    /// Her reserve tanks.
    pub reserve: Reserve,
    /// Her ammunition.
    pub ammunition: Ammunition,
}

/// Which of the selectable items that aren't ammunition she has. Neither by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equipped {
    /// Whether she has the grapple beam.
    pub grapple_beam: bool,
    /// Whether she has the x-ray scope.
    pub x_ray_scope: bool,
}

/// Her stock as the frame begins: each ammunition's count, and what she has equipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockAtStart {
    /// Each ammunition's count.
    pub counts: EnumMap<Ammo, u16>,
    /// The items she has equipped.
    pub equipped: Equipped,
}

/// Who moves her this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MovedBy {
    /// The player.
    Player,
    /// A demo playing back.
    Demo,
    /// Something else in the game: neither the player, a demo nor an elevator.
    SomeoneElse,
    /// An elevator.
    Elevator,
}

/// Which way she faces as the HUD reads it: away from the screen or toward it. It is apart from
/// the shared [`Facing`](crate::Facing).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HudFacing {
    /// Away from the screen.
    Away,
    /// Toward the screen.
    Screen,
}

/// The select button this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectButton {
    /// Not pressed.
    NotPressed,
    /// Just pressed.
    Pressed,
}

/// The cancel button this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CancelButton {
    /// Not pressed.
    NotPressed,
    /// Just pressed.
    Pressed,
    /// Held from an earlier frame.
    Held,
}

/// The controls the HUD reads: the select and cancel buttons, and which way she faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Controls {
    /// The select button.
    pub select: SelectButton,
    /// The cancel button.
    pub cancel: CancelButton,
    /// Which way she faces.
    pub facing: HudFacing,
}

/// What mutes the HUD this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mute {
    /// She is grappling.
    Grapple,
    /// She is spin jumping.
    SpinJump,
    /// Time is stopped.
    TimeStopped,
    /// She is wall jumping.
    WallJump,
}

/// What the HUD drops at one point of the frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dropped {
    /// Nothing.
    Nothing,
    /// The selection.
    Selection,
    /// A one-shot item, by itself.
    OneShotItemAlone,
}

/// Her room as the mini-map reads it: its top-left cell, and its size in blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    /// Its top-left cell.
    pub cell: Pair<i32>,
    /// Its size in blocks.
    pub blocks: Pair<u16>,
}

/// What the mini-map reads in a frame. It holds no map: the map is passed beside these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MiniMapInputs {
    /// Whether the mini-map runs this frame.
    pub runs: bool,
    /// Whether the mini-map is turned on this frame.
    pub turned_on: bool,
    /// Her position.
    pub position: Pair<u16>,
    /// Her room.
    pub room: Room,
    /// Whether she has collected the area's map.
    pub map_collected: bool,
}

/// Whether the escape countdown runs this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CountdownRuns {
    /// It counts on and is shown.
    MaintainCountdown,
    /// It is only shown, without counting.
    PresentationOnly,
}

/// The time a countdown starts at: whole minutes from 0 to 99 and seconds from 0 to 59.
///
/// It loads as `(minutes, seconds)`, and a start outside those bounds is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(u8, u8)", into = "(u8, u8)")]
pub struct StartTime {
    minutes: u8,
    seconds: u8,
}

impl StartTime {
    /// The start at `minutes` and `seconds`, if the minutes are at most 99 and the seconds at
    /// most 59.
    #[must_use]
    pub const fn new(minutes: u8, seconds: u8) -> Option<Self> {
        if minutes <= LAST_START_MINUTE && seconds <= LAST_START_SECOND {
            Some(Self { minutes, seconds })
        } else {
            None
        }
    }

    /// Its whole minutes.
    #[must_use]
    pub const fn minutes(self) -> u8 {
        self.minutes
    }

    /// Its seconds.
    #[must_use]
    pub const fn seconds(self) -> u8 {
        self.seconds
    }
}

impl TryFrom<(u8, u8)> for StartTime {
    type Error = &'static str;

    fn try_from((minutes, seconds): (u8, u8)) -> Result<Self, Self::Error> {
        Self::new(minutes, seconds).ok_or("a start runs from 0 to 99 minutes and 0 to 59 seconds")
    }
}

impl From<StartTime> for (u8, u8) {
    fn from(start: StartTime) -> Self {
        (start.minutes, start.seconds)
    }
}

/// What the escape countdown reads in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountdownInputs {
    /// Whether it runs.
    pub runs: CountdownRuns,
    /// The time it starts at, if one is set.
    pub start: Option<StartTime>,
    /// The frames finished so far.
    pub finished: FinishedFrames,
}

/// Everything the HUD reads in a frame of play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameInputs {
    /// The HUD's frame count.
    pub frame: HudFrames,
    /// Her stock as the frame begins.
    pub stock_at_start: StockAtStart,
    /// Who moves her.
    pub moved_by: MovedBy,
    /// The controls.
    pub controls: Controls,
    /// What the mini-map reads.
    pub mini_map: MiniMapInputs,
    /// Whether Mother Brain is falling.
    pub mother_brain_falls: bool,
    /// Her status.
    pub status: Status,
    /// The item she collected this frame, if any.
    pub collected: Option<SelectableItem>,
    /// What mutes the HUD, if anything.
    pub muted_by: Option<Mute>,
    /// What is dropped before the status bar is drawn.
    pub dropped_before_status_bar: Dropped,
    /// What is dropped after the status bar is drawn.
    pub dropped_after_status_bar: Dropped,
    /// What the escape countdown reads.
    pub countdown: CountdownInputs,
}

/// The parts of a frame of play that vary from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moving {
    /// The HUD's frame count.
    pub frame: HudFrames,
    /// Her stock as the frame begins.
    pub stock_at_start: StockAtStart,
    /// Who moves her.
    pub moved_by: MovedBy,
    /// Which way she faces.
    pub facing: HudFacing,
    /// What the mini-map reads; its `turned_on` isn't read by [`FrameInputs::quiet`].
    pub mini_map: MiniMapInputs,
    /// Her status.
    pub status: Status,
    /// What the escape countdown reads.
    pub countdown: CountdownInputs,
}

impl FrameInputs {
    /// A frame in which only `moving` varies and nothing else happens: no button pressed,
    /// nothing collected or muted, nothing dropped, the mini-map not turned on (the rest of
    /// `moving.mini_map` kept), and Mother Brain not falling.
    #[must_use]
    pub const fn quiet(moving: Moving) -> Self {
        Self {
            frame: moving.frame,
            stock_at_start: moving.stock_at_start,
            moved_by: moving.moved_by,
            controls: Controls {
                select: SelectButton::NotPressed,
                cancel: CancelButton::NotPressed,
                facing: moving.facing,
            },
            mini_map: MiniMapInputs {
                turned_on: false,
                ..moving.mini_map
            },
            mother_brain_falls: false,
            status: moving.status,
            collected: None,
            muted_by: None,
            dropped_before_status_bar: Dropped::Nothing,
            dropped_after_status_bar: Dropped::Nothing,
            countdown: moving.countdown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use enum_map::enum_map;

    const fn stock(count: u16, capacity: u16) -> Stock {
        Stock { count, capacity }
    }

    fn full_ammunition() -> Ammunition {
        Ammunition::new(enum_map! {
            Ammo::Missiles => stock(999, 999),
            Ammo::SuperMissiles => stock(99, 99),
            Ammo::PowerBombs => stock(5, 99),
        })
        .unwrap()
    }

    #[test]
    fn hud_frames_count_up_and_wrap_from_255_to_0() {
        assert_eq!(HudFrames(0).counted_up(), HudFrames(1));
        assert_eq!(HudFrames(u8::MAX).counted_up(), HudFrames(0));
    }

    #[test]
    fn ammunition_holds_999_missiles_and_99_of_each_other() {
        let ammunition = full_ammunition();
        assert_eq!(ammunition.of(Ammo::PowerBombs), &stock(5, 99));
        assert_eq!(
            ammunition
                .stocks()
                .map(|(ammo, _)| ammo)
                .collect::<Vec<_>>(),
            [Ammo::Missiles, Ammo::SuperMissiles, Ammo::PowerBombs]
        );
        let past = |ammo, stock| {
            let mut stocks = EnumMap::default();
            stocks[ammo] = stock;
            Ammunition::new(stocks)
        };
        assert!(past(Ammo::Missiles, stock(1_000, 0)).is_none());
        assert!(past(Ammo::Missiles, stock(0, 1_000)).is_none());
        assert!(past(Ammo::SuperMissiles, stock(100, 100)).is_none());
        assert!(past(Ammo::PowerBombs, stock(0, 100)).is_none());
        assert!(past(Ammo::PowerBombs, stock(99, 99)).is_some());
    }

    #[test]
    fn ammunition_new_and_try_from_take_each_bound_and_refuse_one_past_it() {
        let only = |ammo, stock| {
            let mut stocks = EnumMap::default();
            stocks[ammo] = stock;
            stocks
        };
        let refused = Err("a stock holds at most 999 missiles or 99 of another ammunition");
        for (ammo, at, past) in [
            (Ammo::Missiles, stock(999, 0), stock(1_000, 0)),
            (Ammo::Missiles, stock(0, 999), stock(0, 1_000)),
            (Ammo::SuperMissiles, stock(99, 0), stock(100, 0)),
            (Ammo::SuperMissiles, stock(0, 99), stock(0, 100)),
            (Ammo::PowerBombs, stock(99, 0), stock(100, 0)),
            (Ammo::PowerBombs, stock(0, 99), stock(0, 100)),
        ] {
            let held = |ammunition: Ammunition| *ammunition.of(ammo);
            assert_eq!(Ammunition::new(only(ammo, at)).map(held), Some(at));
            assert_eq!(Ammunition::try_from(only(ammo, at)).map(held), Ok(at));
            assert_eq!(Ammunition::new(only(ammo, past)), None);
            assert_eq!(Ammunition::try_from(only(ammo, past)), refused);
        }
    }

    #[test]
    fn start_time_holds_99_minutes_and_59_seconds() {
        let start = StartTime::new(99, 59).unwrap();
        assert_eq!((start.minutes(), start.seconds()), (99, 59));
        assert!(StartTime::new(0, 0).is_some());
        assert!(StartTime::new(100, 0).is_none());
        assert!(StartTime::new(0, 60).is_none());
    }

    #[test]
    fn start_time_try_from_takes_99_minutes_and_59_seconds_and_refuses_past_them() {
        let parts = |start: StartTime| (start.minutes(), start.seconds());
        assert_eq!(StartTime::try_from((0, 0)).map(parts), Ok((0, 0)));
        assert_eq!(StartTime::try_from((99, 59)).map(parts), Ok((99, 59)));
        let refused = Err("a start runs from 0 to 99 minutes and 0 to 59 seconds");
        assert_eq!(StartTime::try_from((100, 0)), refused);
        assert_eq!(StartTime::try_from((0, 60)), refused);
    }

    fn moving() -> Moving {
        Moving {
            frame: HudFrames(9),
            stock_at_start: StockAtStart {
                counts: enum_map! { Ammo::Missiles => 4, Ammo::SuperMissiles => 2, Ammo::PowerBombs => 1 },
                equipped: Equipped {
                    grapple_beam: true,
                    x_ray_scope: false,
                },
            },
            moved_by: MovedBy::Demo,
            facing: HudFacing::Screen,
            mini_map: MiniMapInputs {
                runs: true,
                turned_on: true,
                position: Pair { x: 120, y: 80 },
                room: Room {
                    cell: Pair { x: -2, y: 3 },
                    blocks: Pair { x: 2, y: 1 },
                },
                map_collected: true,
            },
            status: Status {
                energy: Energy {
                    now: 50,
                    capacity: 99,
                },
                reserve: Reserve {
                    energy: Energy {
                        now: 0,
                        capacity: 100,
                    },
                    mode: ReserveMode::Auto,
                },
                ammunition: full_ammunition(),
            },
            countdown: CountdownInputs {
                runs: CountdownRuns::MaintainCountdown,
                start: StartTime::new(3, 0),
                finished: FinishedFrames(77),
            },
        }
    }

    #[test]
    fn a_quiet_frame_keeps_what_moves_and_has_nothing_else_happen() {
        let moving = moving();
        assert_eq!(
            FrameInputs::quiet(moving),
            FrameInputs {
                frame: moving.frame,
                stock_at_start: moving.stock_at_start,
                moved_by: moving.moved_by,
                controls: Controls {
                    select: SelectButton::NotPressed,
                    cancel: CancelButton::NotPressed,
                    facing: HudFacing::Screen,
                },
                mini_map: MiniMapInputs {
                    turned_on: false,
                    ..moving.mini_map
                },
                mother_brain_falls: false,
                status: moving.status,
                collected: None,
                muted_by: None,
                dropped_before_status_bar: Dropped::Nothing,
                dropped_after_status_bar: Dropped::Nothing,
                countdown: moving.countdown,
            }
        );
    }
}
