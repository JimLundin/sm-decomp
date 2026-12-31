use super::{
    Axis, BeamSpeed, BeamTurn, Contact, ContactRecord, ContactRefusal, ContactResponse,
    EventRecord, Operation, Pair, Rules, ScriptedWorld, ShootButton, ShootPress, ShotCooldown,
    ShotSlot, State, UpdateAfter, UpdateBefore, World, contact_value, content, event_value, input,
    slot_number, state, state_value, suite_case,
};
use crate::{EquipmentActivity, PowerAdmission, PowerPose, PowerRefusal, PowerSelection};
use hud::{Ammo, CancelButton, SelectButton, Selectable, Selection};
use serde::Deserialize;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use types::{Facing, WholeEnergy};

const SPAWN: &str = "W-whole-spawn";
const FLIGHT: &str = "W-whole-flight-2";
const MISSILES: Selectable = Selectable::Ammo(Ammo::Missiles);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Exchange {
    entries: Vec<String>,
    case: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    fixture: Option<String>,
    select: Option<SelectButton>,
    cancel: Option<CancelButton>,
    entering_cooldown: Option<u16>,
    entering_selection: Option<String>,
    grapple: Option<String>,
    absent: Option<String>,
    shoot: Option<ShootButton>,
    fresh_shoot: Option<ShootPress>,
    pose: Option<String>,
    world: Option<Vec<ContactResponse>>,
    refuse: Option<String>,
    staged: Vec<String>,
    expected_weapon: Option<String>,
    expected_slots: Option<Vec<String>>,
    expected: Option<String>,
    expected_count: Option<u16>,
    expected_cooldown: Option<u16>,
    finish_selection: Option<String>,
    finish_outcome: Option<String>,
    switch_events: usize,
    retry: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QueryPhase {
    Muzzle,
    Flight,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FlightResponse {
    Scripted,
    Refuse,
}

#[derive(Clone)]
struct ExchangeWorld {
    staged: Rc<RefCell<Vec<String>>>,
    world: ScriptedWorld,
    phase: Cell<QueryPhase>,
    flight: FlightResponse,
}

impl World for ExchangeWorld {
    type Refusal = ();

    fn check_launch(&self, _centre: Pair<u16>, _velocity: Pair<BeamSpeed>) -> Result<(), ()> {
        self.phase.set(QueryPhase::Muzzle);
        Ok(())
    }

    fn contact_cell(&mut self, contact: &Contact, ordinal: u16) -> Result<ContactResponse, ()> {
        assert_eq!(contact.axis, Axis::Horizontal);
        assert_eq!(ordinal, 0, "the exchange fixture uses one cell per query");
        let slot = slot_number(contact.slot);
        if self.phase.replace(QueryPhase::Flight) == QueryPhase::Muzzle {
            self.staged.borrow_mut().push(format!("Launch:{slot}"));
        } else {
            if self.flight == FlightResponse::Refuse {
                return Err(());
            }
            self.staged.borrow_mut().push(format!("Flight:{slot}"));
        }
        assert!(
            self.world.responses.get(self.world.visits.len()).is_some(),
            "query without a world response"
        );
        Ok(self.world.contact_cell(contact, ordinal).unwrap())
    }

    fn contact_point(&mut self, _: ShotSlot, _: Pair<u16>) -> Result<ContactResponse, ()> {
        panic!("the Power fixture uses cell contacts")
    }
}

fn fixture(id: &str) -> (UpdateBefore, UpdateAfter) {
    let Operation::Update { before, after } = suite_case(id).unwrap().operation else {
        panic!("{id}: expected complete update fixture");
    };
    (*before, *after)
}

fn hud_pictures() -> hud::HudPictures {
    let picture = hud::Picture::new(0).unwrap();
    let look = hud::Look::unflipped(picture);
    hud::HudPictures {
        blank: picture,
        digits: [look; 10],
        full_tank: look,
        empty_tank: look,
        reserve_sign: [[look; 2]; 3],
        icons: hud::Icons {
            missiles: [[look; 3]; 2],
            super_missiles: [[look; 2]; 2],
            power_bombs: [[look; 2]; 2],
            grapple_beam: [[look; 2]; 2],
            x_ray_scope: [[look; 2]; 2],
        },
        map_blank: look,
        diagonal: picture,
    }
}

fn hud_fixture(case: &Case) -> (hud::HudState, hud::FrameInputs) {
    let selection = match case.entering_selection.as_deref() {
        None => Selection::None,
        Some("Missiles") => Selection::Item(MISSILES),
        Some(value) => panic!("unknown entering selection {value}"),
    };
    let controls = hud::Controls {
        facing: Facing::Right,
        select: case.select.unwrap_or(SelectButton::NotPressed),
        cancel: case.cancel.unwrap_or(CancelButton::NotPressed),
    };
    let mut stock_at_start = hud::StockAtStart {
        counts: Default::default(),
        equipped: Default::default(),
    };
    stock_at_start.counts[Ammo::Missiles] = 1;
    let energy = WholeEnergy::ZERO;
    let mut supplies = types::supplies::Supplies {
        energy_capacity: energy,
        reserve: types::supplies::Reserve {
            energy,
            capacity: energy,
            mode: types::supplies::ReserveMode::NoTank,
        },
        ammunition: Default::default(),
    };
    supplies.ammunition[Ammo::Missiles] = types::supplies::Stock {
        count: 1,
        capacity: 1,
    };
    (
        hud::HudState {
            selection,
            grid: hud::HudGrid::filled(hud_pictures().blank_cell()),
            shown: hud::Shown::default(),
            explored: Default::default(),
            mini_map: hud::MiniMapPower::Off,
            countdown: hud::Countdown::Dormant,
        },
        hud::FrameInputs {
            frame: hud::FrameCount(0),
            stock_at_start,
            moved_by: hud::MovedBy::Player,
            controls,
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
            energy,
            supplies,
            collected: None,
            click_context: hud::ClickContext::Unrestricted,
            dropped_before_bar: hud::Dropped::Nothing,
            dropped_after_bar: hud::Dropped::Nothing,
            countdown: hud::CountdownInputs {
                runs: hud::CountdownRuns::PresentationOnly,
                start: None,
                finished: hud::FinishedFrames(0),
            },
        },
    )
}

#[derive(Debug, PartialEq)]
struct Published {
    state: State,
    hud: hud::HudState,
    contacts: Vec<ContactRecord>,
    weapons: Vec<EventRecord>,
    frame: Option<hud::FrameOutputs>,
}

fn run(case: &Case, restored: Option<(State, hud::HudState)>) -> Published {
    let (fixture, _) = fixture(case.fixture.as_deref().unwrap_or(SPAWN));
    let mut state = state(&fixture.state).unwrap();
    if let Some(cooldown) = case.entering_cooldown {
        state.cooldown = ShotCooldown(cooldown);
    }
    let mut input = input(&fixture.input);
    if let Some(shoot) = case.shoot {
        input.cannon.shoot = shoot;
    }
    if let Some(press) = case.fresh_shoot {
        input.cannon.new_press = press;
    }
    let (hud, inputs) = hud_fixture(case);
    let (mut state, mut hud) = restored.unwrap_or((state, hud));
    let entering = (state.clone(), hud.clone());

    let staged = Rc::new(RefCell::new(Vec::new()));
    let mut world = ExchangeWorld {
        staged: Rc::clone(&staged),
        world: ScriptedWorld::cells(case.world.as_ref().map_or_else(
            || fixture.world.unwrap(),
            |responses| responses.iter().map(|&response| vec![response]).collect(),
        )),
        phase: Cell::new(QueryPhase::Flight),
        flight: match case.refuse.as_deref() {
            None => FlightResponse::Scripted,
            Some("First flight cell after passing muzzle") => FlightResponse::Refuse,
            Some(value) => panic!("unknown world refusal {value}"),
        },
    };
    let beam = content(&fixture.content).unwrap();
    let turn = BeamTurn::new(input, &beam, Rules::REFERENCE, &mut world)
        .space_ordinary_power(&mut state)
        .unwrap();
    staged
        .borrow_mut()
        .push(format!("Spacing:{}", turn.cooldown().frames()));
    let controlled = hud.selection.run_item_controls(
        hud::ItemControls::Ran,
        hud::ItemControlInputs {
            controls: inputs.controls,
            moved_by: inputs.moved_by,
            stock: inputs.stock_at_start,
        },
    );
    let (label, selection) = match controlled.selection {
        Selection::None => ("None", PowerSelection::None),
        Selection::OneShot(item) if item == MISSILES => {
            ("OneShotMissiles", PowerSelection::OneShot(item))
        }
        other => panic!("unexpected control result {other:?}"),
    };
    staged.borrow_mut().push(format!("Controls:{label}"));
    let pose = match case.pose.as_deref() {
        None => PowerPose::Standing,
        Some("SpinJump") => PowerPose::SpinJump,
        Some(value) => panic!("unknown pose {value}"),
    };
    let grapple = match case.grapple.as_deref() {
        None => EquipmentActivity::Inactive,
        Some("Active") => EquipmentActivity::Active,
        Some(value) => panic!("unknown grapple observation {value}"),
    };
    let result = turn.continue_power(PowerAdmission {
        selection,
        pose,
        active_beams: Default::default(),
        charge: 0,
        hyper: EquipmentActivity::Inactive,
        grapple,
    });
    let (weapons, frame) = match result {
        Ok(events) => {
            assert_eq!(case.expected, None);
            let frame = hud
                .finish_play_frame(
                    hud::HudContent {
                        look: hud::HudLook {
                            rules: &hud::Rules::reference(),
                            pictures: &hud_pictures(),
                        },
                        map: &hud::SamusMap::default(),
                    },
                    &inputs,
                    controlled,
                )
                .unwrap();
            (events.iter().map(event_value).collect(), Some(frame))
        }
        Err(refusal) => {
            assert_eq!(case.expected.as_deref(), Some("Unchanged"));
            if world.flight == FlightResponse::Refuse {
                assert!(matches!(
                    refusal,
                    PowerRefusal::World(ContactRefusal::Cell { ordinal: 0, .. })
                ));
            } else {
                assert_eq!(refusal, PowerRefusal::UnsupportedPower);
            }
            staged.borrow_mut().push("Refused".into());
            assert_eq!((&state, &hud), (&entering.0, &entering.1));
            assert!(world.world.visits.is_empty());
            (Vec::new(), None)
        }
    };
    assert_eq!(*staged.borrow(), case.staged, "{}", case.id);
    let published = Published {
        state,
        hud,
        contacts: world.world.visits.iter().map(contact_value).collect(),
        weapons,
        frame,
    };
    check_published(case, &published);
    published
}

fn check_published(case: &Case, published: &Published) {
    let Published {
        state,
        hud,
        contacts,
        weapons,
        frame,
    } = published;
    if let Some(id) = &case.expected_weapon {
        let (_, expected) = fixture(id);
        assert_eq!(state_value(state), expected.state, "{}", case.id);
        assert_eq!(*weapons, expected.events, "{}", case.id);
        assert_eq!(*contacts, expected.contacts, "{}", case.id);
    } else if let Some(expected_slots) = &case.expected_slots {
        let (_, retained) = fixture(FLIGHT);
        let (_, spawned) = fixture(SPAWN);
        let mut expected = retained.state;
        let mut expected_contacts = Vec::new();
        let mut expected_events = Vec::new();
        assert_eq!(expected_slots.first().map(String::as_str), Some(FLIGHT));
        if let [_, second] = &expected_slots[..] {
            assert_eq!(second, SPAWN);
            expected.slots[1] = spawned.state.slots[0].clone();
            expected_contacts.extend(spawned.contacts.into_iter().map(|mut contact| {
                contact.slot = 1;
                contact
            }));
            expected_events = vec![
                EventRecord::FireSound { slot: 1 },
                spawned.events[1].clone(),
            ];
        }
        expected_contacts.extend(retained.contacts);
        expected.count = case.expected_count.unwrap();
        expected.cooldown = case.expected_cooldown.unwrap();
        assert_eq!(state_value(state), expected, "{}", case.id);
        assert_eq!(*contacts, expected_contacts, "{}", case.id);
        assert_eq!(*weapons, expected_events, "{}", case.id);
    } else {
        assert!(weapons.is_empty());
        assert!(contacts.is_empty());
    }
    if let Some(cooldown) = case.expected_cooldown {
        assert_eq!(state.cooldown.frames(), cooldown);
    }
    if let Some(count) = case.expected_count {
        assert_eq!(state.count.active_shots(), count);
    }
    let hud_events = frame
        .as_ref()
        .map_or(&[][..], |output| output.events.as_slice());
    assert_eq!(hud_events.len(), case.switch_events, "{}", case.id);
    if let Some(selection) = case.finish_selection.as_deref() {
        assert_eq!(selection, "None");
        assert_eq!(hud.selection, Selection::None);
    }
    if let Some(outcome) = case.finish_outcome.as_deref() {
        assert_eq!(outcome, "CanSwitch:Missiles:None");
        assert_eq!(
            frame.as_ref().unwrap().item_control_outcome,
            hud::ItemControlOutcome::Ran(hud::ItemControlAnswer {
                eligibility: hud::ItemSwitchEligibility::CanSwitch,
                before: Some(MISSILES),
                after: None,
            }),
        );
        assert_eq!(hud_events, [hud::HudEvent::Switched { item: None }]);
    }
}

#[test]
fn pinned_ordinary_power_owner_exchange() {
    let exchange: Exchange = vector_file::load("ordinary-power-launch").unwrap();
    assert_eq!(
        exchange.entries,
        ["OrdinaryPowerAdmission", "ShotSpacing", "Switching"]
    );
    assert_eq!(exchange.case.len(), 11);
    for case in &exchange.case {
        if let Some(absent) = &case.absent {
            assert_eq!(absent, "grapple");
            assert_eq!(case.staged, ["Refused"]);
            assert_eq!(case.expected.as_deref(), Some("Unchanged"));
            assert_eq!(case.switch_events, 0);
            continue;
        }
        let retry = case.retry.as_ref().map(|id| {
            exchange
                .case
                .iter()
                .find(|candidate| &candidate.id == id)
                .unwrap()
        });
        let published = run(case, None);
        if let Some(expected) = retry {
            let restored = (published.state, published.hud);
            assert_eq!(run(expected, Some(restored)), run(expected, None));
        }
    }
}
