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
fn ammunition_gives_each_stock_in_the_huds_order() {
    let ammunition = full_ammunition();
    assert_eq!(ammunition.of(Ammo::PowerBombs), &stock(5, 99));
    assert_eq!(
        ammunition
            .stocks()
            .map(|(ammo, _)| ammo)
            .collect::<Vec<_>>(),
        [Ammo::Missiles, Ammo::SuperMissiles, Ammo::PowerBombs]
    );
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
fn start_time_new_and_try_from_take_99_minutes_and_59_seconds_and_refuse_past_them() {
    let parts = |start: StartTime| (start.minutes(), start.seconds());
    for (minutes, seconds) in [(0, 0), (99, 59)] {
        let held = (minutes, seconds);
        assert_eq!(StartTime::new(minutes, seconds).map(parts), Some(held));
        assert_eq!(StartTime::try_from(held).map(parts), Ok(held));
    }
    let refused = Err("a start runs from 0 to 99 minutes and 0 to 59 seconds");
    for (minutes, seconds) in [(100, 0), (0, 60)] {
        assert_eq!(StartTime::new(minutes, seconds), None);
        assert_eq!(StartTime::try_from((minutes, seconds)), refused);
    }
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
                energy: 0,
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
