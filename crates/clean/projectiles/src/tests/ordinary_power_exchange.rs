use super::{
    Axis, BeamSpeed, BeamTurn, Contact, ContactRecord, ContactRefusal, ContactResponse,
    EventRecord, Operation, Pair, Rules, ScriptedWorld, ShootButton, ShootPress, ShotSlot, State,
    UpdateAfter, UpdateBefore, World, contact_value, content, event_value, input, slot_number,
    state, state_value, suite_case,
};
use crate::{EquipmentActivity, PowerAdmission, PowerPose, PowerRefusal};
use hud::{Ammo, CancelButton, SelectButton, Selectable, Selection};
use serde::Deserialize;

use std::sync::mpsc::{self, Sender};
use types::{Facing, WholeEnergy};

const SPAWN: &str = "W-whole-spawn";
const FLIGHT: &str = "W-whole-flight-2";
const MISSILES: Selectable = Selectable::Ammo(Ammo::Missiles);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Exchange {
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

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Spacing(u16),
    Controls(Selection),
    Launch,
    Cell(usize),
    Refused,
}

fn expected_steps(label: &str) -> Vec<Step> {
    match label {
        "Controls:None" => vec![Step::Controls(Selection::None)],
        "Controls:OneShotMissiles" => vec![Step::Controls(Selection::OneShot(MISSILES))],
        "Refused" => vec![Step::Refused],
        other => match other.split_once(':') {
            Some(("Spacing", frames)) => vec![Step::Spacing(frames.parse().unwrap())],
            Some(("Launch", slot)) => vec![Step::Launch, Step::Cell(slot.parse().unwrap())],
            Some(("Flight", slot)) => vec![Step::Cell(slot.parse().unwrap())],
            _ => panic!("unknown step {other}"),
        },
    }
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

    flight: FlightResponse,
}

impl World for ExchangeWorld {
    type Refusal = ();

    fn check_launch(&self, _centre: Pair<u16>, _velocity: Pair<BeamSpeed>) -> Result<(), ()> {
        self.staged.send(Step::Launch).unwrap();
        Ok(())
    }

    fn contact_cell(&mut self, contact: &Contact, ordinal: u16) -> Result<ContactResponse, ()> {
        assert_eq!(contact.axis, Axis::Horizontal);
        assert_eq!(ordinal, 0, "the exchange fixture uses one cell per query");
        let slot = slot_number(contact.slot);
        if self.flight == FlightResponse::Refuse && self.world.visits.len() == 1 {
            return Err(());
        }
        self.staged.send(Step::Cell(slot)).unwrap();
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

struct Fixture {
    before: UpdateBefore,
    after: UpdateAfter,
}

fn fixture(id: &str) -> Fixture {
    update_fixture(suite_case(id).unwrap().operation).expect("complete update fixture")
}
fn update_fixture(operation: Operation) -> Option<Fixture> {
    let Operation::Update { before, after } = operation else {
        return None;
    };
    Some(Fixture {
        before: *before,
        after: *after,
    })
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

fn supplies() -> types::supplies::Supplies {
    let energy = WholeEnergy::ZERO;
    types::supplies::Supplies {
        energy_capacity: energy,
        reserve: types::supplies::Reserve {
            energy,
            capacity: energy,
            mode: types::supplies::ReserveMode::NoTank,
        },
        ammunition: enum_map::enum_map! {Ammo::Missiles=>types::supplies::Stock{count:1,capacity:1},_=>types::supplies::Stock::default()},
    }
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

fn start(case: &Case) -> hud::ItemControlInputs {
    let controls = hud::Controls {
        facing: Facing::Right,
        select: case.select.unwrap_or(SelectButton::NotPressed),
        cancel: case.cancel.unwrap_or(CancelButton::NotPressed),
    };
    hud::ItemControlInputs {
        controls,
        moved_by: hud::MovedBy::Player,
        stock: hud::StockAtStart {
            counts: enum_map::enum_map! {Ammo::Missiles=>1,_=>0},
            equipped: types::Set::default(),
        },
    }
}

fn later() -> hud::LaterInputs {
    hud::LaterInputs {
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

type Staged = Sender<Step>;
fn exchange_world(
    case: &Case,
    responses: Option<Vec<Vec<ContactResponse>>>,
    staged: &Staged,
) -> ExchangeWorld {
    let script = match &case.world {
        None => responses.unwrap(),
        Some(rows) => rows.iter().map(|&response| vec![response]).collect(),
    };
    ExchangeWorld {
        staged: staged.clone(),
        world: ScriptedWorld::cells(script),
        flight: match case.refuse.as_deref() {
            None => FlightResponse::Scripted,
            Some("First flight cell after passing muzzle") => FlightResponse::Refuse,
            Some(value) => panic!("unknown world refusal {value}"),
        },
    }
}

fn admission(case: &Case, selection: Selection) -> PowerAdmission {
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

fn finish(visit: hud::PlayFrame<'_>) -> hud::FrameOutputs {
    visit
        .finish(
            hud::HudContent {
                look: hud::HudLook {
                    rules: &hud::Rules::reference(),
                    pictures: &hud_pictures(),
                },
                map: &hud::SamusMap::default(),
            },
            later(),
        )
        .unwrap()
}

fn entering_fixture(case: &Case) -> UpdateBefore {
    let before = fixture(case.fixture.as_deref().unwrap_or(SPAWN)).before;
    let cannon = before.input.cannon;
    UpdateBefore {
        state: super::StateRecord {
            cooldown: match case.entering_cooldown {
                Some(value) => value,
                None => before.state.cooldown,
            },
            ..before.state
        },
        input: super::InputRecord {
            cannon: super::CannonRecord {
                shoot: case.shoot.or(cannon.shoot),
                new_press: case.fresh_shoot.or(cannon.new_press),
                ..cannon
            },
            ..before.input
        },
        ..before
    }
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

#[derive(Clone, Debug, PartialEq)]
struct Owners {
    state: State,
    hud: hud::HudState,
}
struct Effects {
    weapons: Vec<EventRecord>,
    frame: Option<hud::FrameOutputs>,
}

fn visit(
    case: &Case,
    owners: &mut Owners,
    fixture: &UpdateBefore,
    world: &mut ExchangeWorld,
) -> Effects {
    let staged = world.staged.clone();
    let beam = content(&fixture.content).unwrap();
    let turn = BeamTurn::new(input(&fixture.input), &beam, Rules::REFERENCE, world)
        .space_ordinary_power(&mut owners.state)
        .unwrap();

    staged
        .send(Step::Spacing(turn.cooldown().frames()))
        .unwrap();
    let frame = owners
        .hud
        .begin_play_frame(hud::ItemControls::Ran, start(case));
    staged.send(Step::Controls(frame.selection())).unwrap();
    match turn.continue_power(admission(case, frame.selection())) {
        Ok(events) => {
            assert_eq!(case.expected, None);
            Effects {
                weapons: events.iter().map(event_value).collect(),
                frame: Some(finish(frame)),
            }
        }
        Err(refusal) => {
            assert_eq!(case.expected.as_deref(), Some("Unchanged"));
            check_refusal(world.flight, &refusal);
            staged.send(Step::Refused).unwrap();
            Effects {
                weapons: vec![],
                frame: None,
            }
        }
    }
}

fn run(case: &Case, restored: Option<Owners>) -> Published {
    let fixture = entering_fixture(case);
    let entering = match restored {
        Some(saved) => saved,
        None => Owners {
            state: state(&fixture.state).unwrap(),
            hud: entering_hud(case),
        },
    };
    let mut owners = entering.clone();
    let (staged, trace) = mpsc::channel();
    let mut world = exchange_world(case, fixture.world.clone(), &staged);
    let effects = visit(case, &mut owners, &fixture, &mut world);
    if effects.frame.is_none() {
        assert_eq!(owners, entering);
        assert_eq!(world.world.visits, []);
    }
    let expected: Vec<_> = case
        .staged
        .iter()
        .flat_map(|label| expected_steps(label))
        .collect();
    assert_eq!(
        trace.try_iter().collect::<Vec<_>>(),
        expected,
        "{}",
        case.id
    );
    let published = Published {
        state: owners.state,
        hud: owners.hud,
        contacts: world.world.visits.iter().map(contact_value).collect(),
        weapons: effects.weapons,
        frame: effects.frame,
    };
    check_published(case, &published);
    published
}

fn expected_state(
    case: &Case,
    retained: &UpdateAfter,
    extra: Option<&UpdateAfter>,
) -> super::StateRecord {
    let slots = retained
        .state
        .slots
        .iter()
        .enumerate()
        .map(|(index, slot)| match (extra, index) {
            (Some(added), 1) => added.state.slots.first().unwrap().clone(),
            _ => slot.clone(),
        })
        .collect();
    super::StateRecord {
        slots,
        count: case.expected_count.unwrap(),
        cooldown: case.expected_cooldown.unwrap(),
    }
}

fn check_slots(case: &Case, published: &Published, expected_slots: &[String]) {
    let Published {
        state,
        contacts,
        weapons,
        ..
    } = published;

    let retained = fixture(FLIGHT).after;
    assert_eq!(expected_slots.first().map(String::as_str), Some(FLIGHT));
    let extra = match expected_slots {
        [_] => None,
        [_, second] => {
            assert_eq!(second, SPAWN);
            Some(fixture(SPAWN).after)
        }
        _ => panic!("unexpected slots"),
    };
    let expected = expected_state(case, &retained, extra.as_ref());
    let expected_events = match &extra {
        Some(added) => vec![
            EventRecord::FireSound { slot: 1 },
            added.events.get(1).unwrap().clone(),
        ],
        None => vec![],
    };
    let expected_contacts: Vec<_> = extra
        .into_iter()
        .flat_map(|added| added.contacts)
        .map(|contact| ContactRecord { slot: 1, ..contact })
        .chain(retained.contacts)
        .collect();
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
    match case {
        Case {
            expected_weapon: Some(id),
            expected_slots: None,
            ..
        } => {
            let expected = fixture(id).after;
            assert_eq!(state_value(state), expected.state, "{}", case.id);
            assert_eq!(*weapons, expected.events, "{}", case.id);
            assert_eq!(*contacts, expected.contacts, "{}", case.id);
        }
        Case {
            expected_slots: Some(slots),
            expected_weapon: None,
            ..
        } => check_slots(case, published, slots),
        Case {
            expected_slots: None,
            expected_weapon: None,
            ..
        } => {
            assert_eq!(weapons.as_slice(), []);
            assert_eq!(contacts.as_slice(), []);
        }
        _ => panic!("conflicting expectations"),
    }
    check_counters(case, state);
    check_hud(case, hud, frame.as_ref());
}

fn check_counters(case: &Case, state: &State) {
    if let Some(cooldown) = case.expected_cooldown {
        assert_eq!(state.cooldown.frames(), cooldown);
    }
    if let Some(count) = case.expected_count {
        assert_eq!(state.count.active_shots(), count);
    }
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

const BOUNDARY: &str = "missing-grapple-refuses";
const LATE: &str = "late-flight-refusal";
const CANCEL: &str = "cancel-launch";
const OWNERS: [&str; 10] = [
    "neutral-launch",
    "select-refuses",
    "select-control",
    CANCEL,
    "grapple-refuses",
    "single-spacing",
    "released-flight",
    "standing-second-shot",
    "suppressed-flight",
    LATE,
];
fn check_boundary(case: &Case) {
    assert!(matches!(
        case,
        Case {
            id: _,
            absent: Some(_),
            staged: _,
            expected: Some(_),
            switch_events: 0,
            fixture: None,
            select: None,
            cancel: None,
            entering_cooldown: None,
            entering_selection: None,
            grapple: None,
            shoot: None,
            fresh_shoot: None,
            pose: None,
            world: None,
            refuse: None,
            expected_weapon: None,
            expected_slots: None,
            expected_count: None,
            expected_cooldown: None,
            finish_selection: None,
            finish_outcome: None,
            retry: None
        }
    ));
    assert_eq!(case.absent.as_deref(), Some("grapple"));
    assert_eq!(case.staged, ["Refused"]);
    assert_eq!(case.expected.as_deref(), Some("Unchanged"));
}
impl Exchange {
    fn named(&self, id: &str) -> &Case {
        self.case.iter().find(|row| row.id == id).unwrap()
    }
    pub(super) fn validate(&self) {
        assert_eq!(
            self.entries,
            ["OrdinaryPowerAdmission", "ShotSpacing", "Switching"]
        );
        let names: std::collections::BTreeSet<_> =
            self.case.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(names.len(), self.case.len(), "duplicate exchange ID");
        assert_eq!(names, OWNERS.into_iter().chain([BOUNDARY]).collect());
        check_boundary(self.named(BOUNDARY));
        for id in OWNERS {
            let case = self.named(id);
            assert_ne!(case.staged.len(), 0);
            assert_eq!(case.absent, None);
            assert_eq!(
                case.retry.as_deref(),
                if id == LATE { Some(CANCEL) } else { None }
            );
        }
        check_pose_pair(
            self.named("standing-second-shot"),
            self.named("suppressed-flight"),
        );
    }
}

#[test]
fn pinned_ordinary_power_owner_exchange() {
    let exchange = super::read_suite().unwrap().ordinary_power_launch;

    let visits: std::collections::BTreeMap<_, _> = OWNERS
        .into_iter()
        .map(|id| (id, run(exchange.named(id), None)))
        .collect();
    let late = exchange.named(LATE);
    assert_eq!(late.entering_cooldown, Some(1));
    let refused = visits.get(LATE).expect("late refusal visit");
    assert_eq!(refused.state.cooldown.frames(), 1);
    let restored = Owners {
        state: refused.state.clone(),
        hud: refused.hud.clone(),
    };
    let control = visits.get(CANCEL).expect("cancel control visit");
    let retry = run(exchange.named(CANCEL), Some(restored));
    assert_eq!(&retry, control);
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
