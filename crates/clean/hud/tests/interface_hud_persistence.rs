#![cfg(test)]

use enum_map::EnumMap;
use hud::{
    Ammo, BegunCountdown, CancelButton, ClickContext, ColourSet, Controls, Countdown, CountdownAge,
    CountdownInputs, CountdownPlace, CountdownRuns, Dropped, FinishedFrames, Flip, FrameCount,
    FrameInputs, Grid, HerMap, HudEvent, HudGrid, HudPictures, HudState, Icons, Look, MapCellSet,
    MiniMapInputs, MiniMapPower, MovedBy, Pair, Picture, RejectedCountdown, Room, Rules,
    SelectButton, Selectable, Selection, Shown, StartTime, StockAtStart, Tile, TimeLeft,
    UnsupportedFrame,
};
use sound::{
    CueAllowance, CueId, CueQueue, EffectBank, EffectBankRow, EffectDisposition, EffectOccasion,
    EffectOffer, EffectOfferResult, EffectSender, OfferCurrent, OfferPermission, SenderCheckpoint,
    SenderProgress, SenderState, SoundGroup, SoundsWaiting,
};
use std::collections::VecDeque;
use types::supplies::{Reserve, ReserveMode, Stock, Supplies};
use types::{Facing, WholeEnergy};

fn begun() -> Countdown {
    Countdown::Begun(BegunCountdown {
        time_left: TimeLeft::new(0, 42, 17).unwrap(),
        age: CountdownAge::new(96).unwrap(),
        place: CountdownPlace::new(Pair {
            x: 175 * 256 + 96,
            y: 90 * 256 + 13,
        })
        .unwrap(),
    })
}

const fn at(x: i32, y: i32) -> Pair<i32> {
    Pair { x, y }
}

const fn look(index: u16, flip: Flip) -> Look {
    Look {
        picture: Picture::new(index).unwrap(),
        flip,
    }
}

fn fixture_grid() -> HudGrid {
    let mut grid = HudGrid::filled(Tile::new(look(0, Flip::None), ColourSet::new(0).unwrap()));
    for y in 0_i32..3 {
        for x in 0..32 {
            let index = u16::try_from(y.wrapping_mul(32).wrapping_add(x)).unwrap();
            let flip = [Flip::None, Flip::Across, Flip::Down, Flip::Both]
                .get(usize::from(index % 4))
                .copied()
                .unwrap();
            grid.set(
                at(x, y),
                Tile::new(
                    look(index, flip),
                    ColourSet::new(u8::try_from(index % 8).unwrap()).unwrap(),
                ),
            );
        }
    }
    grid.set(
        at(31, 2),
        Tile::new(look(1023, Flip::Both), ColourSet::new(7).unwrap()),
    );
    grid
}

fn fixture_explored() -> MapCellSet {
    let mut explored = MapCellSet::default();
    explored.extend((0_i32..32).flat_map(explored_row));
    explored.extend([at(31, 30), at(32, 31), at(63, 31)]);
    explored
}

fn explored_row(y: i32) -> Vec<Pair<i32>> {
    (0_i32..64)
        .filter(|x| x.wrapping_mul(3).wrapping_add(y) % 5 == 0)
        .map(|x| at(x, y))
        .collect()
}

fn state(countdown: Countdown) -> HudState {
    let grid = fixture_grid();
    let explored = fixture_explored();
    HudState {
        grid,
        shown: Shown {
            energy: u16::MAX,
            ammo: EnumMap::from_array([0, 999, u16::MAX]),
            highlighted: Some(Selectable::XRayScope),
        },
        selection: Selection::OneShot(Selectable::Ammo(Ammo::Missiles)),
        explored,
        mini_map: MiniMapPower::Off,
        countdown,
    }
}

fn restore(original: HudState) -> HudState {
    let text = {
        let state = original;
        toml::to_string(&state).unwrap()
    };
    toml::from_str(&text).unwrap()
}

#[test]
fn complete_state_round_trips_all_selection_and_power_cases() {
    let items = EnumMap::<Selectable, ()>::default();
    let cases = std::iter::once(Selection::None).chain(
        items
            .into_iter()
            .flat_map(|(item, ())| [Selection::Item(item), Selection::OneShot(item)]),
    );
    for selection in cases {
        for mini_map in [MiniMapPower::On, MiniMapPower::Off] {
            let base = state(Countdown::Dormant);
            let shown = base.shown;
            let control = HudState {
                selection,
                mini_map,
                shown: Shown {
                    highlighted: selection.item(),
                    ..shown
                },
                ..base
            };
            assert_eq!(restore(control.clone()), control);
        }
    }
}

fn digit_look(digit: usize) -> Look {
    look(
        710_u16.wrapping_add(u16::try_from(digit).unwrap()),
        Flip::Across,
    )
}

fn pictures() -> HudPictures {
    HudPictures {
        blank: Picture::new(701).unwrap(),
        digits: std::array::from_fn(digit_look),
        full_tank: look(730, Flip::Both),
        empty_tank: look(731, Flip::Down),
        reserve_sign: std::array::repeat(std::array::repeat(look(740, Flip::Across))),
        icons: Icons {
            missiles: std::array::repeat(std::array::repeat(look(750, Flip::Down))),
            super_missiles: std::array::repeat(std::array::repeat(look(751, Flip::Both))),
            power_bombs: std::array::repeat(std::array::repeat(look(752, Flip::Across))),
            grapple_beam: std::array::repeat(std::array::repeat(look(753, Flip::None))),
            x_ray_scope: std::array::repeat(std::array::repeat(look(754, Flip::Down))),
        },
        map_blank: look(760, Flip::Across),
        diagonal: Picture::new(761).unwrap(),
    }
}

fn fixture_map() -> HerMap {
    let mut map = HerMap::default();
    for y in 0_i32..32 {
        for x in 0_i32..66 {
            map.pictures.set(
                at(x, y),
                look(
                    u16::try_from(y.wrapping_mul(66).wrapping_add(x) % 1024).unwrap(),
                    Flip::Both,
                ),
            );
        }
        map.charted.extend(
            (0_i32..66)
                .filter(|x| x.wrapping_add(y) % 3 == 0)
                .map(|x| at(x, y)),
        );
    }
    map
}

fn switch_supplies() -> Supplies {
    Supplies {
        energy_capacity: WholeEnergy::new(1499).unwrap(),
        reserve: Reserve {
            energy: WholeEnergy::new(1).unwrap(),
            capacity: WholeEnergy::new(100).unwrap(),
            mode: ReserveMode::Automatic,
        },
        ammunition: EnumMap::from_array([
            Stock {
                count: 999,
                capacity: 999,
            },
            Stock {
                count: 99,
                capacity: 99,
            },
            Stock {
                count: 0,
                capacity: 99,
            },
        ]),
    }
}

fn switch_inputs() -> FrameInputs {
    FrameInputs {
        frame: FrameCount(17),
        stock_at_start: StockAtStart {
            counts: EnumMap::from_array([999, 99, 0]),
            equipped: types::set_of([types::Item::GrappleBeam, types::Item::XRayScope]),
        },
        moved_by: MovedBy::Player,
        controls: Controls {
            select: SelectButton::Pressed,
            cancel: CancelButton::Held,
            facing: Facing::Left,
        },
        mini_map: MiniMapInputs {
            runs: hud::MiniMapTurn::Runs,
            turned_on: hud::MiniMapWake::TurnOn,
            position: Pair { x: 0, y: 0 },
            room: Room {
                cell: at(32, 30),
                blocks: Pair { x: 16, y: 16 },
            },
            map_collected: hud::AreaMap::Collected,
        },
        mother_brain_falls: hud::MotherBrainFall::NoFall,
        energy: WholeEnergy::new(349).unwrap(),
        supplies: switch_supplies(),
        collected: None,
        click_context: ClickContext::Unrestricted,
        dropped_before_status_bar: Dropped::Nothing,
        dropped_after_status_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: CountdownRuns::MaintainCountdown,
            start: None,
            finished: FinishedFrames(65_535),
        },
    }
}

#[test]
fn fresh_restoration_continues_with_equal_complete_state_and_events() {
    let mut control = state(begun());
    let mut restored = restore(control.clone());
    let pictures = pictures();
    let map = fixture_map();
    let inputs = switch_inputs();
    let rules = Rules::reference();
    let content = hud::HudContent {
        look: hud::HudLook {
            rules: &rules,
            pictures: &pictures,
        },
        map: &map,
    };
    let outputs = control.frame_of_play(content, &inputs).unwrap();
    assert_eq!(
        restored.frame_of_play(content, &inputs),
        Ok(outputs.clone())
    );
    check_switched(&outputs);
    assert_eq!(restored, control);
    assert_ne!(control.countdown, begun(), "the countdown ran");
    let mut another_switch = control.clone();
    let next = another_switch.frame_of_play(content, &inputs).unwrap();
    assert_click_admission([&outputs.events, &next.events]);
    let settled = settled_inputs(inputs);
    let reloaded = &mut restore(restored);
    assert_eq!(
        reloaded.frame_of_play(content, &settled),
        control.frame_of_play(content, &settled)
    );
    assert_eq!(*reloaded, control);
}

fn settled_inputs(inputs: FrameInputs) -> FrameInputs {
    let FrameInputs {
        controls, mini_map, ..
    } = inputs;
    let MiniMapInputs { room, .. } = mini_map;
    FrameInputs {
        frame: FrameCount(0),
        controls: Controls {
            select: SelectButton::NotPressed,
            ..controls
        },
        mini_map: MiniMapInputs {
            room: Room {
                cell: at(63, 30),
                ..room
            },
            ..mini_map
        },
        ..inputs
    }
}

fn click_bank(click: EffectOffer) -> EffectBank {
    EffectBank::new([
        EffectBankRow::new(
            CueId::PlainSpin,
            SoundGroup::Action,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            click.cue,
            SoundGroup::Action,
            click.occasion,
            CueAllowance::Six,
        ),
        EffectBankRow::new(
            CueId::Footstep,
            SoundGroup::Contact,
            EffectOccasion::Usual,
            CueAllowance::Six,
        ),
    ])
    .unwrap()
}

fn check_switched(outputs: &hud::FrameOutputs) {
    let super_missiles = Selectable::Ammo(Ammo::SuperMissiles);
    assert_eq!(
        outputs.events,
        [
            HudEvent::Switched {
                item: Some(super_missiles),
            },
            HudEvent::Click(sound::EffectOffer::usual(sound::CueId::ItemSwitchClick))
        ]
    );
    assert_eq!(
        outputs.selection_after_controls,
        Selection::OneShot(super_missiles)
    );
    check_switch_outcome(outputs.item_control_outcome, super_missiles);
}

fn assert_click_admission(turns: [&[HudEvent]; 2]) {
    let offers = turns.map(|events| match events {
        &[HudEvent::Switched { .. }, HudEvent::Click(offer)] => Some(offer),
        _ => None,
    });
    let click = EffectOffer::usual(CueId::ItemSwitchClick);
    assert_eq!(offers, [Some(click); 2]);
    let bank = click_bank(click);
    let action = VecDeque::from([CueId::PlainSpin; 5]);
    let contact = VecDeque::from([CueId::Footstep; 8]);
    let mut sender = EffectSender::restore(&bank, queued(&action, &contact)).unwrap();
    let actual = offers.map(|offer| sender.offer(offer.unwrap()).unwrap());
    let report = |waiting, result| EffectOfferResult {
        cue: click.cue,
        occasion: click.occasion,
        queue: SoundGroup::Action,
        allowance: CueAllowance::Six,
        waiting: SoundsWaiting::new(waiting).unwrap(),
        permission: OfferPermission::Enabled,
        result,
    };
    assert_eq!(
        actual,
        [
            report(5, EffectDisposition::Joined),
            report(6, EffectDisposition::AtLimit),
        ]
    );
    let selected_action = action.into_iter().chain([click.cue]).collect();
    assert_eq!(sender.state(), &queued(&selected_action, &contact));
}

fn queued(action: &VecDeque<CueId>, contact: &VecDeque<CueId>) -> SenderCheckpoint {
    let empty = VecDeque::new();
    let cues = EnumMap::from_array([action, &empty, contact]);
    SenderCheckpoint {
        senders: cues.map(ready_sender),
        ..SenderCheckpoint::new(OfferCurrent::ENABLED)
    }
}

fn ready_sender(_: SoundGroup, cues: &VecDeque<CueId>) -> SenderState {
    SenderState {
        queue: CueQueue::try_from(cues.clone()).unwrap(),
        progress: SenderProgress::Ready,
    }
}

fn check_switch_outcome(outcome: hud::ItemControlOutcome, after: Selectable) {
    assert_eq!(
        outcome,
        hud::ItemControlOutcome::Ran(hud::ItemControlAnswer {
            eligibility: hud::ItemSwitchEligibility::CanSwitch,
            before: Some(Selectable::Ammo(Ammo::Missiles)),
            after: Some(after),
        })
    );
}

const STOCK_OF_FIVE: Stock = Stock {
    count: 5,
    capacity: 5,
};

fn shown_only_supplies() -> Supplies {
    Supplies {
        energy_capacity: WholeEnergy::new(99).unwrap(),
        reserve: Reserve {
            energy: WholeEnergy::ZERO,
            capacity: WholeEnergy::new(100).unwrap(),
            mode: ReserveMode::Automatic,
        },
        ammunition: EnumMap::from_array([STOCK_OF_FIVE, STOCK_OF_FIVE, STOCK_OF_FIVE]),
    }
}

fn shown_only_inputs() -> FrameInputs {
    FrameInputs {
        frame: FrameCount(0),
        stock_at_start: StockAtStart {
            counts: EnumMap::from_array([5, 5, 5]),
            equipped: types::Set::default(),
        },
        moved_by: MovedBy::Player,
        controls: Controls {
            select: SelectButton::Pressed,
            cancel: CancelButton::NotPressed,
            facing: Facing::Left,
        },
        mini_map: MiniMapInputs {
            runs: hud::MiniMapTurn::Runs,
            turned_on: hud::MiniMapWake::TurnOn,
            position: Pair { x: 0, y: 0 },
            room: Room {
                cell: at(10, 10),
                blocks: Pair { x: 16, y: 16 },
            },
            map_collected: hud::AreaMap::Uncollected,
        },
        mother_brain_falls: hud::MotherBrainFall::NoFall,
        energy: WholeEnergy::new(7).unwrap(),
        supplies: shown_only_supplies(),
        collected: None,
        click_context: ClickContext::Unrestricted,
        dropped_before_status_bar: Dropped::Selection,
        dropped_after_status_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: CountdownRuns::PresentationOnly,
            start: StartTime::new(1, 0),
            finished: FinishedFrames(3),
        },
    }
}

#[test]
fn a_start_on_a_frame_that_only_shows_the_countdown_is_refused_before_any_effect() {
    let map = HerMap::default();
    let mut hud = state(begun());
    let before = hud.clone();
    let inputs = shown_only_inputs();
    assert_eq!(
        hud.frame_of_play(
            hud::HudContent {
                look: hud::HudLook {
                    rules: &Rules::reference(),
                    pictures: &pictures()
                },
                map: &map
            },
            &inputs
        ),
        Err(UnsupportedFrame::StartWhilePresenting)
    );
    assert_eq!(hud, before);
}

#[test]
fn a_begun_countdown_round_trips_and_its_parts_keep_their_ranges() {
    let control = state(begun());
    assert_eq!(restore(control.clone()), control);
    assert_eq!(
        CountdownAge::try_from(97),
        Err(types::bounded::OutOfRange {
            number: 97,
            min: 0,
            max: 96
        })
    );
    assert_eq!(
        TimeLeft::try_from(600_000),
        Err(RejectedCountdown::TimeTooLong)
    );
    for outside in [
        Pair {
            x: 220 * 256 + 1,
            y: 48 * 256,
        },
        Pair {
            x: 128 * 256,
            y: 48 * 256 - 1,
        },
    ] {
        assert_eq!(
            CountdownPlace::try_from(outside),
            Err(RejectedCountdown::PlaceOffSlide),
            "{outside:?}"
        );
    }
}

#[test]
fn colour_sets_and_pictures_keep_their_ranges() {
    for invalid in [8, 255] {
        assert_eq!(
            ColourSet::try_from(invalid),
            Err(types::bounded::OutOfRange {
                number: u16::from(invalid),
                min: 0,
                max: 7
            }),
            "colour {invalid}"
        );
    }
    for invalid in [1024, 65535] {
        assert_eq!(
            Picture::try_from(invalid),
            Err(types::bounded::OutOfRange {
                number: invalid,
                min: 0,
                max: 1023
            }),
            "picture {invalid}"
        );
    }
    for number in 0..8 {
        let decoded = ColourSet::try_from(number).unwrap();
        assert_eq!(Some(decoded), ColourSet::new(number));
        assert_eq!(u8::from(decoded), number);
    }
}

#[test]
fn generic_grid_retains_copy_full_extents_and_outside_behavior() {
    let mut grid = Grid::<u16, 35, 34>::filled(0);
    for y in 0_i32..34 {
        for x in 0..35 {
            grid.set(
                at(x, y),
                u16::try_from(y.wrapping_mul(35).wrapping_add(x)).unwrap(),
            );
        }
    }
    let copied = grid;
    let text = toml::to_string(&grid).unwrap();
    let mut restored: Grid<u16, 35, 34> = toml::from_str(&text).unwrap();
    assert_eq!(restored, copied);
    assert_eq!(restored.get(at(34, 33)), Some(1189));
    for place in [at(-1, 0), at(0, -1), at(35, 0), at(0, 34)] {
        assert_eq!(restored.get(place), None);
        restored.set(place, 42);
    }
    assert_eq!(restored, grid);
    let empty = Grid::<u16, 0, 0>::default();
    let decoded: Grid<u16, 0, 0> = toml::from_str(&toml::to_string(&empty).unwrap()).unwrap();
    assert_eq!(decoded, empty);
}

#[test]
fn saved_grid_membership_requires_named_cases() {
    use types::Membership;

    let membership: Grid<Membership, 2, 1> =
        toml::from_str(r#"rows = [["Absent", "Present"]]"#).unwrap();
    let absent = at(0, 0);
    assert_eq!(membership.get(absent), Some(Membership::Absent));
    let present = at(1, 0);
    assert_eq!(membership.get(present), Some(Membership::Present));
    let outside = at(2, 0);
    assert_eq!(membership.get(outside), None);
    let contained: Vec<Pair<i32>> = [absent, present, outside]
        .into_iter()
        .filter(|&place| membership.has_place(place))
        .collect();
    assert_eq!(contained, [present]);
    assert_eq!(
        toml::from_str::<Grid<Membership, 2, 1>>(&toml::to_string(&membership).unwrap()).unwrap(),
        membership
    );
    assert_ne!(
        toml::from_str::<Grid<Membership, 2, 1>>("rows = [[false, true]]").err(),
        None,
        "membership needs a named case"
    );
}

#[test]
fn saved_item_eligibility_keeps_the_selection_independent() {
    use hud::{ItemControlAnswer, ItemSwitchEligibility};

    for eligibility in [
        ItemSwitchEligibility::CannotSwitch,
        ItemSwitchEligibility::CanSwitch,
    ] {
        let answer: ItemControlAnswer =
            toml::from_str(&format!("eligibility = \"{eligibility:?}\"")).unwrap();
        assert_eq!(
            answer,
            ItemControlAnswer {
                eligibility,
                before: None,
                after: None
            }
        );
        let saved = toml::to_string(&answer).unwrap();
        assert_eq!(toml::from_str::<ItemControlAnswer>(&saved).unwrap(), answer);
    }
    assert_ne!(
        toml::from_str::<ItemControlAnswer>("eligibility = false").err(),
        None,
        "eligibility needs a selection"
    );
    assert_ne!(
        toml::from_str::<ItemControlAnswer>("eligible = true").err(),
        None,
        "eligibility needs a selection"
    );
}
