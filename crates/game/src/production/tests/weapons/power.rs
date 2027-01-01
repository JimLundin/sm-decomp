use super::{
    FiringDirection, Production, ProductionFault, ProjectileFrame, ProjectileOutputs, Unsupported,
    Wrapping,
};
use crate::production::{
    AdmissionFault, Bus, System,
    played::{
        frame::PhysicalControls,
        tests::{blank_hud, hud_pictures},
    },
    power::{Finish, Input, Output, Refusal},
};
use player::controls::{ControllerSample, DrawnControls};
use projectiles::{EquipmentActivity, Event, ShotCooldown, ShotCount, ShotSlot, State};
use types::{
    ControllerButton::{Select, X, Y},
    Pair, WholeEnergy,
    supplies::{Reserve, ReserveMode, Stock, Supplies},
};

const MISSILES: hud::Selectable = hud::Selectable::Ammo(hud::Ammo::Missiles);
const NONE: hud::Selection = hud::Selection::None;

fn supplies() -> Supplies {
    let mut ammunition = enum_map::EnumMap::default();
    ammunition[hud::Ammo::Missiles] = Stock {
        count: 1,
        capacity: 1,
    };
    Supplies {
        energy_capacity: WholeEnergy::ZERO,
        reserve: Reserve {
            energy: WholeEnergy::ZERO,
            capacity: WholeEnergy::ZERO,
            mode: ReserveMode::NoTank,
        },
        ammunition,
    }
}

fn finish(runs: hud::CountdownRuns) -> Finish {
    Finish {
        rules: hud::Rules::reference(),
        pictures: hud_pictures(),
        map: hud::SamusMap::default(),
        inputs: hud::LaterInputs {
            frame: hud::FrameCount(0),
            mini_map: hud::MiniMapInputs {
                runs: hud::MiniMapTurn::Held,
                turned_on: hud::MiniMapWake::Unchanged,
                position: Pair { x: 0, y: 0 },
                room: hud::Room {
                    cell: Pair { x: 0, y: 0 },
                    blocks: Pair { x: 0, y: 0 },
                },
                map_collected: hud::AreaMap::Uncollected,
            },
            mother_brain_falls: hud::MotherBrainFall::NoFall,
            energy: WholeEnergy::ZERO,
            supplies: supplies(),
            collected: None,
            click_context: hud::ClickContext::Unrestricted,
            dropped_before_bar: hud::Dropped::Nothing,
            dropped_after_bar: hud::Dropped::Nothing,
            countdown: hud::CountdownInputs {
                runs,
                start: Some(hud::StartTime::new(1, 0).unwrap()),
                finished: hud::FinishedFrames(3),
            },
        },
    }
}

fn stock() -> hud::StockAtStart {
    let mut counts = enum_map::EnumMap::default();
    counts[hud::Ammo::Missiles] = 1;
    hud::StockAtStart {
        counts,
        equipped: types::Set::default(),
    }
}

fn cancellation() -> PhysicalControls {
    let buttons = types::set_of([X, Y]);
    PhysicalControls {
        sample: ControllerSample {
            held: buttons,
            pressed: buttons,
        },
        bindings: types::save_files::default_controls(),
    }
}

fn position() -> types::Position {
    types::Position {
        x: types::px(Wrapping(124)),
        y: types::px(Wrapping(128)),
    }
}

fn cancel() -> Input {
    Input {
        start: session::modes::WorkStart::Began,
        lock: types::RoomLock::Open,
        pad: types::PadHold::Released,
        clock: projectiles::CannonClock::Running,
        position: position(),
        facing: types::Facing::Right,
        physical: cancellation(),
        drawn: DrawnControls {
            sample: ControllerSample::default(),
        },
        stock: stock(),
        moved_by: hud::MovedBy::Player,
        hud: Box::new(hud::HudState {
            selection: hud::Selection::Item(MISSILES),
            ..blank_hud()
        }),
        later: Some(Box::new(finish(hud::CountdownRuns::MaintainCountdown))),
        pose: projectiles::PowerPose::Standing,
        active_beams: types::Set::default(),
        charge: 0,
        hyper: EquipmentActivity::Inactive,
        grapple: Some(EquipmentActivity::Inactive),
        pending_aim: Some(FiringDirection::Right),
        muzzle: super::cannon(projectiles::MuzzleAim::Forbidden).muzzle,
        previous_muzzle: projectiles::MuzzleAim::Forbidden,
        muzzle_motion: projectiles::MuzzleMotion::Stationary,
        inheritance: projectiles::Inheritance::stationary(),
        camera: projectiles::ScreenOrigin(Pair { x: 0, y: 0 }),
        room: projectiles::RoomScreens(Pair { x: 1, y: 1 }),
        world: super::world(),
        sender: sound::EffectSender::new(
            &sound::EffectBank::new(&[]).unwrap(),
            sound::OfferCurrent::ENABLED,
        ),
    }
}

fn vacant(cooldown: u16) -> Production {
    super::admit(State {
        cooldown: ShotCooldown(cooldown),
        ..State::newly_created()
    })
    .production
}

fn shots(game: &Production) -> &State {
    game.projectiles().unwrap()
}

fn visit(game: &mut Production, input: &Input) -> Result<Bus, ProductionFault> {
    game.advance(ProjectileFrame::Power(input).into())
}

fn result(bus: &Bus) -> &Output {
    match &bus.projectiles {
        Some(ProjectileOutputs::Power(report)) => Some(report.as_ref()),
        _ => None,
    }
    .expect("ordinary Power visit")
}

fn unchanged(game: &mut Production, input: &Input, reason: ProductionFault) {
    let saved = game.save().unwrap();
    let before = game.composed().unwrap().clone();
    let borrowed = input.clone();
    assert_eq!(visit(game, input), Err(reason));
    assert_eq!(&before, game.composed().unwrap());
    assert_eq!(game.save().unwrap(), saved);
    assert_eq!(borrowed.hud, input.hud);
    assert_eq!(borrowed.pending_aim, input.pending_aim);
    assert_eq!(borrowed.world, input.world);
    assert_eq!(borrowed.sender, input.sender);
}

const fn unsupported(reason: Refusal) -> ProductionFault {
    ProductionFault::Unsupported(Unsupported::Power(reason))
}

fn check_cancel(game: &Production, bus: &Bus) {
    let report = result(bus);
    assert_eq!(report.pending_aim, None);
    assert_eq!(report.selection, NONE);
    assert_eq!(
        report.events,
        [
            Event::FireSound {
                slot: ShotSlot::Slot0,
                offer: sound::EffectOffer::usual(sound::CueId::Beam)
            },
            Event::Protection(collision::ProtectionFrames(10)),
            Event::PendingAimConsumed,
        ]
    );
    let state = shots(game);
    assert_eq!(state.count, ShotCount(1));
    assert_eq!(state.cooldown, ShotCooldown(15));
    let body = state.slots[ShotSlot::Slot0].body().unwrap();
    assert_eq!(body.position, super::at_centre(128, 4096));
    assert_eq!(
        body.speed,
        Pair {
            x: projectiles::BeamSpeed(1040),
            y: projectiles::BeamSpeed(0)
        }
    );
    check_hud(report);
}

fn check_hud(report: &Output) {
    let crate::production::power::Completed { hud, frame } = report.completed.as_ref().unwrap();
    assert_eq!(hud.selection, NONE);
    assert_eq!(frame.selection_after_controls, NONE);
    assert_eq!(
        frame.item_control_outcome,
        hud::ItemControlOutcome::Ran(hud::ItemControlAnswer {
            eligibility: hud::ItemSwitchEligibility::CanSwitch,
            before: Some(MISSILES),
            after: None,
        })
    );
    assert_eq!(frame.events, [hud::HudEvent::Switched { item: None }]);
    assert_eq!(frame.countdown.expiry, hud::CountdownExpiry::NoExpiry);
    let timer = match hud.countdown {
        hud::Countdown::Begun(timer) => Some(timer),
        hud::Countdown::Dormant => None,
    }
    .expect("new countdown");
    assert_eq!(timer.time_left.hundredths(), 6000);
    assert_eq!(timer.age.frames(), 0);
    assert_eq!(timer.place.whole_pixels().pixels(), Pair { x: 128, y: 128 });
}

fn check_retry(game: &mut Production, input: &Input, reference: &Production, bus: &Bus) {
    let mut restored = game.restore_from(&game.save().unwrap()).unwrap();
    for retry in [game, &mut restored] {
        assert_eq!(visit(retry, input).unwrap(), *bus);
        assert_eq!(retry.composed().unwrap(), reference.composed().unwrap());
        assert_eq!(retry.save().unwrap(), reference.save().unwrap());
    }
}

#[test]
fn refusing_the_hud_after_flight_rolls_back_the_whole_turn() {
    use data::level::{BlockKind, Bts};
    let input = cancel();
    let mut reference = vacant(1);
    let bus = visit(&mut reference, &input).unwrap();
    check_cancel(&reference, &bus);
    let rejected = Input {
        later: Some(Box::new(finish(hud::CountdownRuns::PresentationOnly))),
        ..input.clone()
    };
    let hud = unsupported(Refusal::Hud(hud::UnsupportedFrame::StartWhilePresenting));
    let mut game = vacant(1);
    let setup = crate::production::weapons::BeamSetup {
        content: &super::content(),
        rules: projectiles::Rules::REFERENCE,
    };
    let staged = rejected.check_staged_flight(shots(&game), setup, result(&bus));
    assert_eq!(&staged, shots(&reference));
    unchanged(&mut game, &rejected, hud);

    let cells = super::with_block(&super::open_cells(), 120, BlockKind::SpecialAir(Bts(0)));
    let reactive = super::QuietBeamWorld::new(16, 16, &cells).unwrap();
    for sample in [&input, &rejected] {
        let blocked = Input {
            world: reactive.clone(),
            ..sample.clone()
        };
        unchanged(&mut game, &blocked, super::REACTIVE_WORLD);
    }
    unchanged(&mut game, &rejected, hud);
    check_retry(&mut game, &input, &reference, &bus);
}

#[test]
fn missing_grapple_precedes_the_offer_and_active_grapple_reaches_the_weapon() {
    let input = cancel();
    let mut game = vacant(1);
    let missing = Input {
        grapple: None,
        ..input.clone()
    };
    unchanged(&mut game, &missing, unsupported(Refusal::MissingGrapple));
    let active = Input {
        grapple: Some(EquipmentActivity::Active),
        ..input.clone()
    };
    unchanged(&mut game, &active, unsupported(Refusal::UnsupportedPower));

    let locked = Input {
        lock: types::RoomLock::Locked,
        pad: types::PadHold::Holding,
        ..missing
    };
    unchanged(&mut game, &locked, unsupported(Refusal::MissingGrapple));
    let inactive = Input {
        grapple: Some(EquipmentActivity::Inactive),
        ..locked
    };
    unchanged(
        &mut game,
        &inactive,
        unsupported(Refusal::Opportunity(play::WeaponRefusal::LockedPad)),
    );
    let mut reference = vacant(1);
    let bus = visit(&mut reference, &input).unwrap();
    check_cancel(&reference, &bus);
    check_retry(&mut game, &input, &reference, &bus);
}

#[test]
fn ordinary_power_content_rejects_an_occupied_missile_slot_at_admission() {
    let fixture = super::admit(State::newly_created());
    let missile = super::holding(projectiles::ShotBody {
        kind: projectiles::ShotKind::Missile(projectiles::MissileLaunch::Launched),
        ..super::flying_body(128, 2)
    });
    let start = super::State {
        projectiles: Some(Box::new(missile)),
        ..super::State::default()
    };
    let admitted = Production::admit(
        Box::new(start),
        types::set_of([System::Projectiles]),
        fixture.content,
        fixture.rules,
    );
    assert_eq!(
        admitted.err(),
        Some(AdmissionFault::Weapons(
            crate::weapons_projectiles_bridge::Fault::Applicability
        ))
    );
}

fn neutral(sample: ControllerSample) -> Input {
    Input {
        hud: Box::new(blank_hud()),
        physical: PhysicalControls {
            sample,
            bindings: types::save_files::default_controls(),
        },
        ..cancel()
    }
}

#[test]
fn selection_precedes_release_and_spacing_is_spent_once() {
    let select = neutral(ControllerSample {
        held: types::set_of([X, Y, Select]),
        pressed: types::set_of([X, Select]),
    });
    let mut game = vacant(0);
    assert_eq!(select.early_selection(), hud::Selection::OneShot(MISSILES));
    unchanged(&mut game, &select, unsupported(Refusal::UnsupportedPower));
    let cancelled = neutral(ControllerSample {
        held: types::set_of([X, Y]),
        pressed: types::set_of([X]),
    });
    let bus = visit(&mut game, &cancelled).unwrap();
    assert_eq!(shots(&game).count, ShotCount(1));
    assert_eq!(result(&bus).completed.as_ref().unwrap().frame.events, []);
    let mut waiting = vacant(2);
    let input = neutral(ControllerSample {
        held: types::set_of([X]),
        pressed: types::set_of([X]),
    });
    let _ = visit(&mut waiting, &input).unwrap();
    assert_eq!(shots(&waiting).cooldown, ShotCooldown(1));
    assert_eq!(shots(&waiting).count, ShotCount(0));
    let mut ready = vacant(0);
    let _ = visit(&mut ready, &input).unwrap();
    assert_eq!(shots(&game), shots(&ready));
}

#[test]
fn spin_jump_only_suppresses_the_second_release() {
    let input = neutral(ControllerSample {
        held: types::set_of([X]),
        pressed: types::set_of([X]),
    });
    let mut standing = super::admit(super::state(128, 2)).production;
    let mut spinning = standing.restore_from(&standing.save().unwrap()).unwrap();
    let mut released = super::admit(State {
        cooldown: ShotCooldown(15),
        ..super::state(128, 2)
    })
    .production;
    let _ = visit(&mut standing, &input).unwrap();
    let spin = Input {
        pose: projectiles::PowerPose::SpinJump,
        ..input
    };
    let _ = visit(&mut spinning, &spin).unwrap();
    let release = neutral(ControllerSample::default());
    let _ = visit(&mut released, &release).unwrap();
    let old = &shots(&released).slots[ShotSlot::Slot0];
    assert_eq!(old.body().unwrap().position, super::at_centre(132, 4096));
    assert_eq!(shots(&released).cooldown, ShotCooldown(14));
    assert_eq!(shots(&standing).count, ShotCount(2));
    assert_eq!(shots(&standing).cooldown, ShotCooldown(15));
    assert_eq!(shots(&spinning).count, ShotCount(1));
    assert_eq!(shots(&spinning).cooldown, ShotCooldown(0));
    assert_eq!(&shots(&standing).slots[ShotSlot::Slot0], old);
    assert_eq!(&shots(&spinning).slots[ShotSlot::Slot0], old);
    assert_eq!(shots(&spinning).slots[ShotSlot::Slot1], super::free_slot());
    assert_eq!(
        shots(&standing).slots[ShotSlot::Slot1]
            .body()
            .unwrap()
            .position,
        super::at_centre(128, 4096)
    );
}

#[test]
fn the_previous_draw_rebinds_to_the_current_shoot_button() {
    use types::{
        ControllerButton::B,
        save_files::{Binding, Control},
    };
    let mut bindings = types::save_files::default_controls();
    bindings[Control::Shoot] = Binding::Button(B);
    bindings[Control::Run] = Binding::Button(X);
    let sample = ControllerSample {
        held: types::set_of([B]),
        pressed: types::Set::default(),
    };
    for (button, cooldown) in [(B, 15), (X, 25)] {
        let mut game = vacant(0);
        let input = Input {
            physical: PhysicalControls { sample, bindings },
            drawn: DrawnControls {
                sample: ControllerSample {
                    held: types::set_of([button]),
                    pressed: types::set_of([button]),
                },
            },
            ..neutral(sample)
        };
        let _ = visit(&mut game, &input).unwrap();
        assert_eq!(shots(&game).count, ShotCount(1));
        assert_eq!(shots(&game).cooldown, ShotCooldown(cooldown));
    }
}
