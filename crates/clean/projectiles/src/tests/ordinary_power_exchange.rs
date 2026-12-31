use super::{
    Axis, BeamSpeed, BeamTurn, Contact, ContactRecord, ContactRefusal, ContactResponse,
    EventRecord, Operation, Pair, Rules, ScriptedWorld, ShootButton, ShootPress, ShotSlot, State,
    UpdateAfter, UpdateBefore, World, contact_value, content, event_value, input, slot_number,
    state, state_value, suite_case,
};
use crate::{EquipmentActivity, PowerAdmission, PowerPose, PowerRefusal, PowerSelection};
use hud::{Ammo, CancelButton, SelectButton, Selectable, Selection};
use serde::Deserialize;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use types::{Facing, WholeEnergy};

const SPAWN: &str = "W-whole-spawn";
const FLIGHT: &str = "W-whole-flight-2";
const MISSILES: Selectable = Selectable::Ammo(Ammo::Missiles);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Exchange {
    entries: Vec<String>,
    case: [Case; 11],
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
    staged: Staged,
    world: ScriptedWorld,
    launch: Sender<QueryPhase>,
    phase: Rc<Receiver<QueryPhase>>,
    flight: FlightResponse,
}

impl World for ExchangeWorld {
    type Refusal = ();

    fn check_launch(&self, _centre: Pair<u16>, _velocity: Pair<BeamSpeed>) -> Result<(), ()> {
        self.launch.send(QueryPhase::Muzzle).unwrap();
        Ok(())
    }

    fn contact_cell(&mut self, contact: &Contact, ordinal: u16) -> Result<ContactResponse, ()> {
        assert_eq!(contact.axis, Axis::Horizontal);
        assert_eq!(ordinal, 0, "the exchange fixture uses one cell per query");
        let slot = slot_number(contact.slot);
        let label = match self.phase.try_recv().unwrap_or(QueryPhase::Flight) {
            QueryPhase::Muzzle => "Launch",
            QueryPhase::Flight if self.flight == FlightResponse::Refuse => return Err(()),
            QueryPhase::Flight => "Flight",
        };
        self.staged.send(format!("{label}:{slot}")).unwrap();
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

fn stock() -> (hud::StockAtStart, types::supplies::Supplies) {
    let mut stock_at_start = hud::StockAtStart {
        counts: enum_map::EnumMap::default(),
        equipped: types::Set::default(),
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
        ammunition: enum_map::EnumMap::default(),
    };
    supplies.ammunition[Ammo::Missiles] = types::supplies::Stock {
        count: 1,
        capacity: 1,
    };
    (stock_at_start, supplies)
}

fn entering_hud(case: &Case) -> hud::HudState {
    let selection = match case.entering_selection.as_deref() {
        None => Selection::None,
        Some("Missiles") => Selection::Item(MISSILES),
        Some(value) => panic!("unknown entering selection {value}"),
    };

    hud::HudState {
        selection,
        grid: hud::HudGrid::filled(hud_pictures().blank_cell()),
        shown: hud::Shown::default(),
        explored: hud::Grid::default(),
        mini_map: hud::MiniMapPower::Off,
        countdown: hud::Countdown::Dormant,
    }
}

fn frame_inputs(case: &Case) -> hud::FrameInputs {
    let controls = hud::Controls {
        facing: Facing::Right,
        select: case.select.unwrap_or(SelectButton::NotPressed),
        cancel: case.cancel.unwrap_or(CancelButton::NotPressed),
    };
    let energy = WholeEnergy::ZERO;
    let (stock_at_start, supplies) = stock();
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
    }
}

#[derive(Debug, PartialEq)]
struct Published {
    state: State,
    hud: hud::HudState,
    contacts: Vec<ContactRecord>,
    weapons: Vec<EventRecord>,
    frame: Option<hud::FrameOutputs>,
}

type Staged = Sender<String>;
fn exchange_world(
    case: &Case,
    responses: Option<Vec<Vec<ContactResponse>>>,
    staged: &Staged,
) -> ExchangeWorld {
    let (launch, phase) = mpsc::channel();
    let script = match &case.world {
        None => responses.unwrap(),
        Some(rows) => rows.iter().map(|&response| vec![response]).collect(),
    };
    ExchangeWorld {
        launch,
        phase: Rc::new(phase),
        staged: staged.clone(),
        world: ScriptedWorld::cells(script),
        flight: match case.refuse.as_deref() {
            None => FlightResponse::Scripted,
            Some("First flight cell after passing muzzle") => FlightResponse::Refuse,
            Some(value) => panic!("unknown world refusal {value}"),
        },
    }
}

fn admission(case: &Case, selected: Selection, staged: &Staged) -> PowerAdmission {
    let (label, selection) = match selected {
        Selection::None => ("None", PowerSelection::None),
        Selection::OneShot(item) if item == MISSILES => {
            ("OneShotMissiles", PowerSelection::OneShot(item))
        }
        other @ (Selection::Item(_) | Selection::OneShot(_)) => {
            panic!("unexpected control result {other:?}")
        }
    };
    staged.send(format!("Controls:{label}")).unwrap();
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
    PowerAdmission {
        selection,
        pose,
        active_beams: types::Set::default(),
        charge: 0,
        hyper: EquipmentActivity::Inactive,
        grapple,
    }
}

fn finish(
    hud: &mut hud::HudState,
    inputs: &hud::FrameInputs,
    controlled: hud::ItemControlTurn,
) -> hud::FrameOutputs {
    hud.finish_play_frame(
        hud::HudContent {
            look: hud::HudLook {
                rules: &hud::Rules::reference(),
                pictures: &hud_pictures(),
            },
            map: &hud::SamusMap::default(),
        },
        inputs,
        controlled,
    )
    .unwrap()
}

fn entering_fixture(case: &Case) -> UpdateBefore {
    let (mut fixture, _) = fixture(case.fixture.as_deref().unwrap_or(SPAWN));
    fixture.state.cooldown = case.entering_cooldown.unwrap_or(fixture.state.cooldown);
    let cannon = &mut fixture.input.cannon;
    cannon.shoot = case.shoot.or(cannon.shoot);
    cannon.new_press = case.fresh_shoot.or(cannon.new_press);
    fixture
}

fn item_controls(selection: Selection, inputs: &hud::FrameInputs) -> hud::ItemControlTurn {
    selection.run_item_controls(
        hud::ItemControls::Ran,
        hud::ItemControlInputs {
            controls: inputs.controls,
            moved_by: inputs.moved_by,
            stock: inputs.stock_at_start,
        },
    )
}

fn check_refusal(flight: FlightResponse, refusal: &PowerRefusal<()>) {
    if flight == FlightResponse::Refuse {
        assert!(matches!(
            refusal,
            PowerRefusal::World(ContactRefusal::Cell { ordinal: 0, .. })
        ));
    } else {
        assert_eq!(*refusal, PowerRefusal::UnsupportedPower);
    }
}

fn run(case: &Case, restored: Option<(State, hud::HudState)>) -> Published {
    let fixture = entering_fixture(case);
    let initial = state(&fixture.state).unwrap();
    let input = input(&fixture.input);
    let inputs = frame_inputs(case);
    let (mut state, mut hud) = match restored {
        Some(saved) => saved,
        None => (initial, entering_hud(case)),
    };
    let entering = (state.clone(), hud.clone());

    let (staged, trace) = mpsc::channel();
    let mut world = exchange_world(case, fixture.world, &staged);
    let beam = content(&fixture.content).unwrap();
    let turn = BeamTurn::new(input, &beam, Rules::REFERENCE, &mut world)
        .space_ordinary_power(&mut state)
        .unwrap();
    staged
        .send(format!("Spacing:{}", turn.cooldown().frames()))
        .unwrap();
    let controlled = item_controls(hud.selection, &inputs);
    let admission = admission(case, controlled.selection, &staged);
    let result = turn.continue_power(admission);
    let (weapons, frame) = match result {
        Ok(events) => {
            assert_eq!(case.expected, None);
            let frame = finish(&mut hud, &inputs, controlled);
            (events.iter().map(event_value).collect(), Some(frame))
        }
        Err(refusal) => {
            assert_eq!(case.expected.as_deref(), Some("Unchanged"));
            check_refusal(world.flight, &refusal);
            staged.send("Refused".into()).unwrap();
            assert_eq!((&state, &hud), (&entering.0, &entering.1));
            assert_eq!(world.world.visits.len(), 0);
            (Vec::new(), None)
        }
    };
    assert_eq!(
        trace.try_iter().collect::<Vec<_>>(),
        case.staged,
        "{}",
        case.id
    );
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

fn check_slots(case: &Case, published: &Published, expected_slots: &[String]) {
    let Published {
        state,
        contacts,
        weapons,
        ..
    } = published;
    let (_, retained) = fixture(FLIGHT);
    let (_, spawned) = fixture(SPAWN);
    let mut expected = retained.state;
    let mut expected_contacts = Vec::new();
    let mut expected_events = Vec::new();
    assert_eq!(expected_slots.first().map(String::as_str), Some(FLIGHT));
    if let [_, second] = expected_slots {
        assert_eq!(second, SPAWN);
        *expected.slots.get_mut(1).unwrap() = spawned.state.slots.first().unwrap().clone();
        expected_contacts.extend(spawned.contacts.into_iter().map(|mut contact| {
            contact.slot = 1;
            contact
        }));
        expected_events = vec![
            EventRecord::FireSound { slot: 1 },
            spawned.events.get(1).unwrap().clone(),
        ];
    } else {
        assert_eq!(expected_slots, [FLIGHT]);
    }
    expected_contacts.extend(retained.contacts);
    expected.count = case.expected_count.unwrap();
    expected.cooldown = case.expected_cooldown.unwrap();
    assert_eq!(state_value(state), expected, "{}", case.id);
    assert_eq!(*contacts, expected_contacts, "{}", case.id);
    assert_eq!(*weapons, expected_events, "{}", case.id);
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
        check_slots(case, published, expected_slots);
    } else {
        assert_eq!(weapons.len(), 0);
        assert_eq!(contacts.len(), 0);
    }
    if let Some(cooldown) = case.expected_cooldown {
        assert_eq!(state.cooldown.frames(), cooldown);
    }
    if let Some(count) = case.expected_count {
        assert_eq!(state.count.active_shots(), count);
    }
    check_hud(case, hud, frame.as_ref());
}

fn check_hud(case: &Case, hud: &hud::HudState, frame: Option<&hud::FrameOutputs>) {
    let hud_events = match frame {
        Some(output) => output.events.as_slice(),
        None => &[],
    };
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

fn check_boundary(case: &Case) {
    assert_eq!(case.absent.as_deref(), Some("grapple"));
    assert_eq!(case.grapple, None);
    assert_eq!(case.staged, ["Refused"]);
    assert_eq!(case.expected.as_deref(), Some("Unchanged"));
    assert_eq!(case.switch_events, 0);
    assert_eq!(case.retry, None);
}

impl Exchange {
    fn named(&self, id: &str) -> &Case {
        self.case.iter().find(|case| case.id == id).unwrap()
    }
}

#[test]
fn pinned_ordinary_power_owner_exchange() {
    let exchange = super::read_suite().unwrap().ordinary_power_launch;
    assert_eq!(
        exchange.entries,
        ["OrdinaryPowerAdmission", "ShotSpacing", "Switching"]
    );
    check_boundary(exchange.named("missing-grapple-refuses"));
    check_pose_pair(
        exchange.named("standing-second-shot"),
        exchange.named("suppressed-flight"),
    );
    let owners = [
        "neutral-launch",
        "select-refuses",
        "select-control",
        "cancel-launch",
        "grapple-refuses",
        "single-spacing",
        "released-flight",
        "standing-second-shot",
        "suppressed-flight",
        "late-flight-refusal",
    ];
    assert_eq!(owners.len(), 10);
    let mut visits = std::collections::HashMap::new();
    for id in owners {
        let case = exchange.named(id);
        assert_eq!(case.absent, None);
        if id != "late-flight-refusal" {
            assert_eq!(case.retry, None);
        }
        assert!(visits.insert(id, run(case, None)).is_none());
    }
    assert_eq!(visits.len(), 10);
    let late = exchange.named("late-flight-refusal");
    assert_eq!(late.retry.as_deref(), Some("cancel-launch"));
    assert_eq!(late.entering_cooldown, Some(1));
    let refused = visits.remove(late.id.as_str()).unwrap();
    assert_eq!(refused.state.cooldown.frames(), 1);
    let cancel = exchange.named("cancel-launch");
    let restored = (refused.state, refused.hud);
    assert_eq!(
        &run(cancel, Some(restored)),
        visits.get("cancel-launch").unwrap()
    );
}

fn check_pose_pair(standing: &Case, spin: &Case) {
    assert_eq!(standing.pose, None);
    assert_eq!(spin.pose.as_deref(), Some("SpinJump"));
    for case in [standing, spin] {
        assert_eq!(case.fixture.as_deref(), Some(FLIGHT));
        assert_eq!(case.entering_cooldown, Some(0));
        assert_eq!(case.shoot, Some(ShootButton::Held));
        assert_eq!(case.fresh_shoot, Some(ShootPress::New));
    }
    assert_eq!(standing.world, spin.world);
    assert_eq!(standing.expected_slots.as_ref().unwrap(), &[FLIGHT, SPAWN]);
    assert_eq!(spin.expected_slots.as_ref().unwrap(), &[FLIGHT]);
}
