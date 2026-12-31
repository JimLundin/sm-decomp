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
    power::{Finish, Input, Output, Refusal, Step},
};
use player::controls::{ControllerSample, DrawnControls};
use projectiles::{EquipmentActivity, Event, ShotCooldown, ShotCount, ShotSlot, State};
use std::sync::mpsc::{self, Receiver};
use types::{
    ControllerButton::{Select, X, Y},
    Pair, WholeEnergy,
    supplies::{Reserve, ReserveMode, Stock, Supplies},
};

const MISSILES: hud::Selectable = hud::Selectable::Ammo(hud::Ammo::Missiles);
const NONE: hud::Selection = hud::Selection::None;
const READY: [Step; 3] = [
    Step::Offer,
    Step::Spacing(ShotCooldown(0)),
    Step::Controls(NONE),
];

fn finish() -> Finish {
    let mut ammunition = enum_map::EnumMap::default();
    ammunition[hud::Ammo::Missiles] = Stock {
        count: 1,
        capacity: 1,
    };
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
            supplies: Supplies {
                energy_capacity: WholeEnergy::ZERO,
                reserve: Reserve {
                    energy: WholeEnergy::ZERO,
                    capacity: WholeEnergy::ZERO,
                    mode: ReserveMode::NoTank,
                },
                ammunition,
            },
            collected: None,
            click_context: hud::ClickContext::Unrestricted,
            dropped_before_bar: hud::Dropped::Nothing,
            dropped_after_bar: hud::Dropped::Nothing,
            countdown: hud::CountdownInputs {
                runs: hud::CountdownRuns::MaintainCountdown,
                start: Some(hud::StartTime::new(1, 0).unwrap()),
                finished: hud::FinishedFrames(3),
            },
        },
    }
}

fn cancel() -> (Input, Receiver<Step>) {
    let (probe, log) = mpsc::channel();
    let mut counts = enum_map::EnumMap::default();
    counts[hud::Ammo::Missiles] = 1;
    let buttons = types::set_of([X, Y]);
    let input = Input {
        start: session::modes::WorkStart::Began,
        lock: types::RoomLock::Open,
        pad: types::PadHold::Released,
        clock: projectiles::CannonClock::Running,
        position: types::Position {
            x: types::px(Wrapping(124)),
            y: types::px(Wrapping(128)),
        },
        facing: types::Facing::Right,
        physical: PhysicalControls {
            sample: ControllerSample {
                held: buttons,
                pressed: buttons,
            },
            bindings: types::save_files::default_controls(),
        },
        drawn: DrawnControls {
            sample: ControllerSample::default(),
        },
        stock: hud::StockAtStart {
            counts,
            equipped: types::Set::default(),
        },
        moved_by: hud::MovedBy::Player,
        hud: Box::new(hud::HudState {
            selection: hud::Selection::Item(MISSILES),
            ..blank_hud()
        }),
        later: Some(Box::new(finish())),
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
        probe,
    };
    (input, log)
}

fn vacant(cooldown: u16) -> Production {
    super::admit(State {
        cooldown: ShotCooldown(cooldown),
        ..State::newly_created()
    })
    .production
}

fn shots(game: &Production) -> &State {
    game.state().projectiles.as_deref().unwrap()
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

fn steps(log: &Receiver<Step>) -> Vec<Step> {
    log.try_iter().collect()
}

fn unchanged(game: &mut Production, input: &Input, reason: ProductionFault) {
    let saved = game.save().unwrap();
    let before = game.state().clone();
    let borrowed = input.clone();
    assert_eq!(visit(game, input), Err(reason));
    assert_eq!(&before, game.state());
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
    let (hud, frame) = report.completed.as_ref().unwrap();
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
        assert_eq!(retry.state(), reference.state());
        assert_eq!(retry.save().unwrap(), reference.save().unwrap());
    }
}

#[test]
fn refusing_the_hud_after_flight_rolls_back_the_whole_turn() {
    use data::level::{BlockKind, Bts};
    let (input, log) = cancel();
    let mut reference = vacant(1);
    let bus = visit(&mut reference, &input).unwrap();
    check_cancel(&reference, &bus);
    let mut success = READY.to_vec();
    success.push(Step::Staged(
        Box::new(play::RunningWeapons {
            shots: shots(&reference).clone(),
            pending_aim: None,
        }),
        result(&bus).events.clone(),
    ));
    assert_eq!(steps(&log), success);

    let mut rejected = input.clone();
    rejected.later.as_mut().unwrap().inputs.countdown.runs = hud::CountdownRuns::PresentationOnly;
    let hud = unsupported(Refusal::Hud(hud::UnsupportedFrame::StartWhilePresenting));
    let mut game = vacant(1);
    unchanged(&mut game, &rejected, hud);
    assert_eq!(steps(&log), success);

    let cells = super::with_block(&super::open_cells(), 120, BlockKind::SpecialAir(Bts(0)));
    let reactive = super::QuietBeamWorld::new(16, 16, &cells).unwrap();
    for sample in [&input, &rejected] {
        let mut blocked = sample.clone();
        blocked.world = reactive.clone();
        unchanged(&mut game, &blocked, super::REACTIVE_WORLD);
        assert_eq!(steps(&log), READY);
    }
    unchanged(&mut game, &rejected, hud);
    assert_eq!(steps(&log), success);
    check_retry(&mut game, &input, &reference, &bus);
}

#[test]
fn missing_grapple_precedes_the_offer_and_active_grapple_reaches_the_weapon() {
    let (mut input, log) = cancel();
    let mut game = vacant(1);
    input.grapple = None;
    unchanged(&mut game, &input, unsupported(Refusal::MissingGrapple));
    assert_eq!(steps(&log), []);
    input.grapple = Some(EquipmentActivity::Active);
    unchanged(&mut game, &input, unsupported(Refusal::UnsupportedPower));
    assert_eq!(steps(&log), READY);

    let mut locked = input.clone();
    locked.lock = types::RoomLock::Locked;
    locked.pad = types::PadHold::Holding;
    locked.grapple = None;
    unchanged(&mut game, &locked, unsupported(Refusal::MissingGrapple));
    assert_eq!(steps(&log), []);
    locked.grapple = Some(EquipmentActivity::Inactive);
    unchanged(
        &mut game,
        &locked,
        unsupported(Refusal::Opportunity(play::WeaponRefusal::LockedPad)),
    );
    assert_eq!(steps(&log), [Step::Offer]);
    input.grapple = Some(EquipmentActivity::Inactive);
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

#[test]
fn selection_precedes_release_and_spacing_is_spent_once() {
    let (mut input, log) = cancel();
    input.hud.selection = NONE;
    input.physical.sample = ControllerSample {
        held: types::set_of([X, Y, Select]),
        pressed: types::set_of([X, Select]),
    };
    let mut game = vacant(0);
    unchanged(&mut game, &input, unsupported(Refusal::UnsupportedPower));
    assert_eq!(
        steps(&log),
        [
            Step::Offer,
            Step::Spacing(ShotCooldown(0)),
            Step::Controls(hud::Selection::OneShot(MISSILES))
        ]
    );
    input.physical.sample = ControllerSample {
        held: types::set_of([X, Y]),
        pressed: types::set_of([X]),
    };
    let bus = visit(&mut game, &input).unwrap();
    assert_eq!(shots(&game).count, ShotCount(1));
    assert_eq!(result(&bus).completed.as_ref().unwrap().1.events, []);
    let mut waiting = vacant(2);
    input.physical.sample.held = types::set_of([X]);
    let _ = visit(&mut waiting, &input).unwrap();
    assert_eq!(shots(&waiting).cooldown, ShotCooldown(1));
    assert_eq!(shots(&waiting).count, ShotCount(0));
    let mut ready = vacant(0);
    let _ = visit(&mut ready, &input).unwrap();
    assert_eq!(shots(&game), shots(&ready));
}

#[test]
fn spin_jump_only_suppresses_the_second_release() {
    let (mut input, _) = cancel();
    input.hud.selection = NONE;
    input.physical.sample = ControllerSample {
        held: types::set_of([X]),
        pressed: types::set_of([X]),
    };
    let mut standing = super::admit(super::state(128, 2)).production;
    let mut spinning = standing.restore_from(&standing.save().unwrap()).unwrap();
    let mut released = super::admit(State {
        cooldown: ShotCooldown(15),
        ..super::state(128, 2)
    })
    .production;
    let _ = visit(&mut standing, &input).unwrap();
    input.pose = projectiles::PowerPose::SpinJump;
    let _ = visit(&mut spinning, &input).unwrap();
    input.pose = projectiles::PowerPose::Standing;
    input.physical.sample = ControllerSample::default();
    let _ = visit(&mut released, &input).unwrap();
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
    let (mut input, _) = cancel();
    input.hud.selection = NONE;
    input.physical.bindings[Control::Shoot] = Binding::Button(B);
    input.physical.bindings[Control::Run] = Binding::Button(X);
    input.physical.sample = ControllerSample {
        held: types::set_of([B]),
        pressed: types::Set::default(),
    };
    for (button, cooldown) in [(B, 15), (X, 25)] {
        let mut game = vacant(0);
        input.drawn.sample = ControllerSample {
            held: types::set_of([button]),
            pressed: types::set_of([button]),
        };
        let _ = visit(&mut game, &input).unwrap();
        assert_eq!(shots(&game).count, ShotCount(1));
        assert_eq!(shots(&game).cooldown, ShotCooldown(cooldown));
    }
}
