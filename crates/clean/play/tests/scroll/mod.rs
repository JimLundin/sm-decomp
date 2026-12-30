use super::{Source, at, door_exports, energy, hud_outputs, hud_state};
use crate::clip_inputs::Clips;

pub(crate) mod scope;
use core::num::Wrapping;
use enum_map::EnumMap;
use hud::HudState;
use play::{
    EarlyMiniMap, HudSample, OrdinaryRoom, Player, RunningFrame, ordinary_doors, ordinary_samples,
};
use player::appearance::{
    AppearanceProgram, AppearanceRules, BoostSound, Charge, Clip, ClipMarks, Control, Figure, Hold,
    Liquid, Pace, Paces, PulseObservations, Reading, Step,
};
use player::movement::{Choices, Dashing, GetawaySlowdown, JumpButton, MovementRules, Phase};
use player::pose::{Action, Pose};
use player::{HerPoses, PlayerContent, PlayerFrame, PlayerReport, Unplayed};
use rooms::doors::Exports;
use serde::{Deserialize, Serialize};
use sound::SoundsWaiting;
use std::collections::BTreeMap;
use tilemap::{
    Frame, Meeting, MotionRefusal, Place, Placement, Places, Request, RoomCells, RoomContent,
    RoomWorld, Run, ScreenChange, Screens, ScreensAtStart, ScreensSize, ScrollRefusal, Touched,
    View,
};
use types::room_cell::{CellKind, Mark, RoomCell};
use types::{
    Buttons, Cell, Facing, Heading, InsidePoint, Look, Pair, Parity, Parts, Picture, Position,
    Radius, ReachedTouch, ScreenKind, Set, Way, World, ZERO,
};
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vector {
    id: FixtureName,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: Source,
    room: RoomRow,
    before: Before,
    cut: NonEmpty<Cut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomRow {
    screens: ScreenGrid,
    heights: [u16; 2],
    scroll: Option<PlacementRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlacementRow {
    cell: [u16; 2],
    screen: [u16; 2],
    becomes: ScreenKind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    player: [u16; 2],
    radius: [u16; 2],
    downward_speed: u16,
    camera: [u16; 2],
    remembered: [u16; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    player: PlayerVisit,
    blocks: Run,
    requests: Vec<Contact>,
    movement: Option<Vec<Contact>>,
    expect: Expect,
    save: Option<CheckpointName>,
    restore: Option<CheckpointName>,
    load: Option<Load>,
}

#[derive(Clone, Copy, Deserialize)]
enum PlayerVisit {
    Admitted(Parity),
    Held,
}

impl PlayerVisit {
    fn inputs(self, carried: &Carried) -> Option<PlayerFrame> {
        match self {
            Self::Admitted(parity) => Some(player_inputs(carried, parity)),
            Self::Held => None,
        }
    }
}

#[derive(Deserialize)]
struct FixtureName(String);

impl FixtureName {
    fn is_named(&self, id: &str) -> bool {
        self.0 == id
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
struct CheckpointName(String);

#[derive(Clone, Deserialize)]
#[serde(try_from = "NonEmpty<NonEmpty<ScreenKind>>")]
struct ScreenGrid {
    size: ScreensSize,
    preset: ScreensAtStart,
}

impl TryFrom<NonEmpty<NonEmpty<ScreenKind>>> for ScreenGrid {
    type Error = String;

    fn try_from(rows: NonEmpty<NonEmpty<ScreenKind>>) -> Result<Self, Self::Error> {
        let width = rows.first().len();
        let None = rows.iter().find(|row| row.len() != width) else {
            return Err("scroll screen rows differ in width".to_owned());
        };
        let across = u8::try_from(width).map_err(|_| "room too wide".to_owned())?;
        let down = u8::try_from(rows.len()).map_err(|_| "room too tall".to_owned())?;
        let size =
            ScreensSize::new(across, down).ok_or_else(|| "invalid screen count".to_owned())?;
        Ok(Self {
            size,
            preset: ScreensAtStart::Preset(rows.into_iter().flatten().collect()),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Load {
    screens: ScreenGrid,
    heights: [u16; 2],
    player: [u16; 2],
    camera: [u16; 2],
    remembered: [u16; 2],
}

#[derive(Clone, Copy, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Contact {
    Inside {
        inside: [u16; 2],
        point: InsidePoint,
    },
    Reached {
        touch: [u16; 2],
        way: ContactWay,
    },
}

#[derive(Clone, Copy, Deserialize)]
enum ContactWay {
    Down,
    Left,
    Look,
    Right,
    Up,
}

fn contact_request(contact: Contact) -> Request {
    match contact {
        Contact::Inside { inside, point } => Request::Meets {
            cell: xy(inside),
            meeting: Meeting::Inside(point),
        },
        Contact::Reached { touch, way } => Request::Meets {
            cell: xy(touch),
            meeting: Meeting::Touch(match way {
                ContactWay::Down => Way::Move(Heading::Down),
                ContactWay::Left => Way::Move(Heading::Left),
                ContactWay::Look => Way::Look,
                ContactWay::Right => Way::Move(Heading::Right),
                ContactWay::Up => Way::Move(Heading::Up),
            }),
        },
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    player: [u16; 2],
    third_kind: ScreenKind,
    changed_kind: Option<ScreenKind>,
    touched: Option<Touched>,
    reserved: usize,
    camera: [u16; 2],
    remembered: [u16; 2],
}

#[derive(Clone)]
struct Installed {
    room: camera::Room,
    scroll: Option<InstalledScroll>,
}

#[derive(Clone, Copy)]
struct InstalledScroll {
    cell: Cell,
    change: ScreenChange,
}

struct RoomInstallation {
    installed: Installed,
    blocks: tilemap::State,
}

struct Checkpoint {
    installed: Installed,
    carried: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Carried {
    player: player::State,
    blocks: tilemap::State,
    camera: camera::Camera,
}

impl Carried {
    fn with_first_place(self, first: Place) -> Self {
        let mut places = self.blocks.places.0;
        places[0] = first;
        Self {
            blocks: tilemap::State {
                places: Places(places),
                ..self.blocks
            },
            ..self
        }
    }
}

struct Candidate {
    carried: Carried,
    report: PlayerReport,
}

fn with_last_reach(report: PlayerReport, room_cell: Cell) -> PlayerReport {
    let outcome = report.outcome.unwrap();
    let mut reached = outcome.reached;
    let last = reached.pop().unwrap();
    reached.push(ReachedTouch { room_cell, ..last });
    PlayerReport {
        outcome: Some(player::movement::Outcome { reached, ..outcome }),
        ..report
    }
}

fn reserved_places(carried: &Carried) -> usize {
    carried
        .blocks
        .places
        .iter()
        .filter(|place| matches!(place, Place::HeldUntilRun))
        .count()
}

fn screen_index(screens: &Screens, screen: types::Screen) -> usize {
    usize::from(screen.y)
        .saturating_mul(usize::from(screens.size.across()))
        .saturating_add(usize::from(screen.x))
}

fn xy<T>([x, y]: [T; 2]) -> Pair<T> {
    Pair { x, y }
}

fn position([x, y]: [u16; 2]) -> Position {
    at(x, y)
}

fn viewport(corner: [u16; 2], remembered: [u16; 2]) -> camera::Camera {
    camera::Camera::initialise(
        camera::ViewPosition(position(corner)),
        camera::RememberedPosition(position(remembered)),
    )
}

fn no_reactions() -> RoomContent {
    RoomContent::default()
}

fn air() -> RoomCell {
    RoomCell {
        kind: CellKind::Air,
        mark: Mark::Number(0),
        look: Look::unflipped(Picture::new(0).unwrap()),
    }
}

impl RoomRow {
    fn camera_room(&self, screens: Pair<usize>) -> camera::Room {
        let [standing, rising] = self.heights;
        camera::Room::new(
            self.screens.preset.kinds().len(),
            screens,
            camera::Heights {
                while_not_rising: Wrapping(standing),
                while_rising: Wrapping(rising),
            },
        )
        .unwrap()
    }

    fn install(&self, preceding: Option<&Screens>) -> RoomInstallation {
        let size = self.screens.size;
        let preset = &self.screens.preset;
        let across = usize::from(size.across());
        let down = usize::from(size.down());
        let room = self.camera_room(Pair { x: across, y: down });
        let width = across.checked_mul(16).unwrap();
        let height = down.checked_mul(16).unwrap();
        let mut blocks = tilemap::State {
            cells: RoomCells::new(
                u8::try_from(width).unwrap(),
                std::iter::repeat_n(air(), width.checked_mul(height).unwrap()).collect(),
            )
            .unwrap(),
            places: Places::default(),
            screens: Screens::at_room_start(size, preset, preceding),
        };
        let scroll = self.scroll.as_ref().map(|row| InstalledScroll {
            cell: xy(row.cell),
            change: ScreenChange {
                screen: xy(row.screen),
                becomes: row.becomes,
            },
        });
        if let Some(InstalledScroll { cell, change }) = scroll {
            blocks
                .start_placements(&[Placement::Scroll {
                    cell,
                    changes: ::std::vec::Vec::from([change]),
                }])
                .unwrap();
        }
        blocks.admit_scroll(&no_reactions()).unwrap();
        RoomInstallation {
            installed: Installed { room, scroll },
            blocks,
        }
    }
}

fn falling(at: Position, action: Action, speed: types::Fixed) -> player::State {
    let player = player::State::appears(at, Facing::Right, energy());
    let figure = player.figure;
    let movement = player.movement;
    let appeared = figure.pose;
    let vertical = movement.vertical;
    let pose = Pose { action, ..appeared };
    player::State {
        figure: Figure { pose, ..figure },
        movement: player::movement::Samus {
            pose,
            choices: Choices::starting_in(pose),
            vertical: player::movement::Vertical {
                phase: Phase::Falling,
                speed,
                ..vertical
            },
            ..movement
        },
        ..player
    }
}

struct BodySize {
    radius: Radius,
    jumping: u16,
}

impl HerPoses for BodySize {
    fn radius(&self, pose: Pose) -> Option<Radius> {
        let radius = self.radius;
        Some(if pose.action == Action::Jumping {
            Pair {
                y: Wrapping(self.jumping),
                ..radius
            }
        } else {
            self.radius
        })
    }

    fn cannon_heading(&self, _: Pose) -> Option<types::weapons::FiringDirection> {
        None
    }
}

fn still_clip() -> Clips {
    let hold = Hold::new(8).unwrap();
    let clip = Clip::new(
        types::program::Program(Vec::from([
            AppearanceProgram::show(hold, None),
            types::program::Step::Family(Control::Again(Step::FIRST)),
        ])),
        ClipMarks::default(),
    );
    let pace = Pace(Vec::from([hold]));
    Clips::new(
        Some(clip),
        Paces {
            boosted: EnumMap::from_array([
                pace.clone(),
                pace.clone(),
                pace.clone(),
                pace.clone(),
                pace.clone(),
            ]),
            plain: pace,
        },
    )
}

fn player_report(
    carried: &Carried,
    body: &BodySize,
    opportunity: PlayerVisit,
) -> Result<PlayerReport, Unplayed<MotionRefusal>> {
    let Some(inputs) = opportunity.inputs(carried) else {
        return Ok(carried.player.held());
    };
    admitted_player_report(carried, body, &inputs)
}

fn player_inputs(carried: &Carried, parity: Parity) -> PlayerFrame {
    PlayerFrame {
        held: Buttons::default(),
        pressed: Buttons::default(),
        items: Set::default().into(),
        parity,
        liquid: Liquid::NONE,
        activities: Set::default(),
        charge: Charge::new(0).unwrap(),
        hurt: PulseObservations {
            suit: Reading::Unreadable,
            grapple: Reading::Unreadable,
        },
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        view_left: carried.camera.position().x.pixel(),
        getaway_slowdown: GetawaySlowdown::NONE,
        getaway_carry: ZERO,
        hit: None,
        energy: energy(),
    }
}

fn admitted_player_report(
    carried: &Carried,
    body: &BodySize,
    inputs: &PlayerFrame,
) -> Result<PlayerReport, Unplayed<MotionRefusal>> {
    let world = RoomWorld {
        cells: &carried.blocks.cells,
        content: &no_reactions(),
        enemies: &[],
    };
    movement_report(&carried.player, body, inputs, &world)
}

fn movement_report(
    state: &player::State,
    body: &BodySize,
    inputs: &PlayerFrame,
    world: &impl World<Reason = MotionRefusal>,
) -> Result<PlayerReport, Unplayed<MotionRefusal>> {
    let cut = RunningFrame {
        player: Player {
            state,
            world,
            content: PlayerContent {
                movement: body,
                appearance: &still_clip(),
                movement_rules: &MovementRules::default(),
                appearance_rules: &AppearanceRules::VANILLA,
            },
        },
        map: EarlyMiniMap::Absent,
    };
    cut.run(inputs, BoostSound::Observed(SoundsWaiting::NONE))
        .map(play::Running::into_candidate)
}

struct Receivers {
    installed: Installed,
    previous: camera::Camera,
    run: Run,
    camera_time: camera::CameraTime,
    content: RoomContent,
    requests: Vec<Request>,
    moving: Set<tilemap::Motion>,
    visits: Vec<super::Visit>,
}

impl Receivers {
    fn new(installed: &Installed, previous: camera::Camera, run: Run) -> Self {
        Self {
            installed: installed.clone(),
            previous,
            run,
            camera_time: camera::CameraTime::Running,
            content: no_reactions(),
            requests: Vec::new(),
            moving: Set::default(),
            visits: Vec::new(),
        }
    }
}

impl OrdinaryRoom for Receivers {
    type Candidate = Candidate;
    type CameraSubject = camera::Samus;
    type Camera = camera::Camera;
    type Body = ();
    type Quake = ();
    type DrawShake = ();
    type QuakeEffects = ();
    type Reach = ();
    type Refusal = ScrollRefusal;

    fn pad(&mut self, candidate: &mut Candidate) {
        self.visits.push(super::Visit::Pad);
        candidate
            .carried
            .player
            .played(candidate.report.samus, &candidate.report, JumpButton::Up);
    }

    fn player_report(candidate: &Candidate) -> &PlayerReport {
        &candidate.report
    }

    fn block_opportunity(&self) -> Run {
        self.run
    }
    fn previous_camera(&self) -> camera::Camera {
        self.previous
    }

    fn blocks(
        &mut self,
        candidate: &mut Candidate,
        frame: Frame,
    ) -> Result<Screens, ScrollRefusal> {
        self.visits.push(super::Visit::Blocks);
        self.requests.extend_from_slice(&frame.requests);
        self.moving = frame.moving;
        let previous = self.previous.position();
        assert_eq!(
            frame.view,
            View(Pair {
                x: previous.x.pixel().0,
                y: previous.y.pixel().0
            })
        );
        candidate
            .carried
            .blocks
            .step_scroll(&tilemap::Rules::default(), &self.content, frame)
            .cloned()
    }

    fn completed_camera_subject(&self, candidate: &Candidate) -> Option<camera::Samus> {
        let movement = candidate.carried.player.movement;
        candidate
            .report
            .outcome
            .as_ref()
            .map(|outcome| camera::Samus {
                position: movement.position,
                facing: movement.pose.facing,
                motion: camera::Motion::Runs(outcome.completed_motion(&movement)),
            })
    }

    fn held_camera_subject(&self, candidate: &Candidate) -> camera::Samus {
        assert_eq!(
            candidate.report.outcome, None,
            "candidate.report.outcome must be None"
        );
        let movement = candidate.carried.player.movement;
        camera::Samus {
            position: movement.position,
            facing: movement.pose.facing,
            motion: camera::Motion::Held,
        }
    }

    fn camera(
        &mut self,
        subject: camera::Samus,
        screens: &Screens,
    ) -> Result<camera::Camera, ScrollRefusal> {
        self.visits.push(super::Visit::Camera);
        Ok(self.previous.step(
            &camera::Rules::REFERENCE,
            &camera::Frame {
                samus: subject,
                room: &self.installed.room,
                screens: &screens.kinds,
                lead: camera::LeadChanges::NONE,
                time: self.camera_time,
            },
        ))
    }

    fn body(&mut self, _: &Candidate, _: &camera::Camera) -> Result<(), ScrollRefusal> {
        Ok(())
    }
    fn hud(&mut self, _: &Candidate) -> Result<HudSample, ScrollRefusal> {
        Ok(HudSample {
            state: hud_state(),
            outputs: hud_outputs(),
        })
    }
    fn flight(&mut self, _: &mut Candidate) -> Result<(), ScrollRefusal> {
        Ok(())
    }
    fn reach(&mut self, _: &mut Candidate) -> Result<(), ScrollRefusal> {
        Ok(())
    }
    fn quake_sample(&mut self, (): &Self::Quake) {}
    fn quake_advance(&mut self, (): &mut Self::Quake) -> Result<(), ScrollRefusal> {
        Ok(())
    }
    fn door(
        &mut self,
        _: &Candidate,
        _: &camera::Camera,
        _: &HudState,
    ) -> Result<Exports, ScrollRefusal> {
        Ok(door_exports())
    }
}

fn geometric_contacts(report: &PlayerReport) -> Vec<Request> {
    report.outcome.iter().flat_map(outcome_contacts).collect()
}

fn outcome_contacts(outcome: &player::movement::Outcome) -> Vec<Request> {
    outcome
        .inside
        .iter()
        .map(|inside| Request::Meets {
            cell: inside.cell,
            meeting: Meeting::Inside(inside.point),
        })
        .chain(
            outcome
                .reached_touches()
                .into_iter()
                .map(|touch| Request::Meets {
                    cell: touch.cell,
                    meeting: Meeting::Touch(touch.way),
                }),
        )
        .collect()
}

fn check_contacts(label: &str, expected: &[Contact], actual: &[Request]) {
    let requests: Vec<Request> = expected.iter().copied().map(contact_request).collect();
    assert_eq!(actual, requests, "{label}: contacts");
}

fn complete(receivers: &mut Receivers, candidate: Candidate) -> Result<Carried, ScrollRefusal> {
    let samples = ordinary_samples(receivers, candidate)?;
    let finished = ordinary_doors(receivers, samples)?;
    let carried = finished.candidate.carried;
    Ok(Carried {
        camera: finished.camera,
        ..carried
    })
}

struct InitialRoom {
    installed: Installed,
    carried: Carried,
    body: BodySize,
}

impl Vector {
    fn start(&self) -> InitialRoom {
        let RoomInstallation { installed, blocks } = self.room.install(None);
        let before = &self.before;
        let carried = Carried {
            blocks,
            player: falling(
                position(before.player),
                Action::Falling,
                types::px(Wrapping(before.downward_speed)),
            ),
            camera: viewport(before.camera, before.remembered),
        };
        let [radius_x, radius_y] = before.radius;
        let body = BodySize {
            radius: Pair {
                x: Wrapping(radius_x),
                y: Wrapping(radius_y),
            },
            jumping: radius_y,
        };
        InitialRoom {
            installed,
            carried,
            body,
        }
    }
}

pub(crate) fn check(vector: &Vector) {
    let InitialRoom {
        installed,
        carried,
        body,
    } = vector.start();
    let start = Progress {
        installed,
        carried,
        body,
        saved: BTreeMap::new(),
    };
    let cuts = vector.cut.iter().enumerate();
    let _ = cuts.fold(start, |state, (number, cut)| state.run(vector, number, cut));
}

fn cut_label(vector: &Vector, number: usize) -> String {
    format!("{} cut {}", vector.id.0, number.saturating_add(1))
}

struct Progress {
    installed: Installed,
    carried: Carried,
    body: BodySize,
    saved: BTreeMap<CheckpointName, Checkpoint>,
}

impl Progress {
    fn run(self, vector: &Vector, number: usize, cut: &Cut) -> Self {
        let label = &cut_label(vector, number);
        let Self {
            installed,
            carried,
            body,
            saved,
        } = self.restored(cut).loaded(cut, vector.before.downward_speed);
        let inputs = cut.player.inputs(&carried);
        let report = scope::report(&carried, &body, inputs.as_ref()).expect(label);
        if let Some(expected) = &cut.movement {
            check_contacts(label, expected, &geometric_contacts(&report));
        }
        let mut receivers = Receivers::new(&installed, carried.camera, cut.blocks);
        let completed = complete(&mut receivers, Candidate { carried, report }).expect(label);
        cut.expect.check(label, &installed, &completed);
        check_contacts(label, &cut.requests, &receivers.requests);
        assert_ordinary_visits(label, &receivers.visits);
        let mut progress = Self {
            installed,
            carried: completed,
            body,
            saved,
        };
        if let Some(name) = &cut.save {
            progress.save(name);
        }
        progress
    }

    fn restored(self, cut: &Cut) -> Self {
        let Some(name) = &cut.restore else {
            return self;
        };
        let checkpoint = self
            .saved
            .get(name)
            .expect("a restore names a saved checkpoint");
        let installed = checkpoint.installed.clone();
        let carried: Carried = toml::from_str(&checkpoint.carried).unwrap();
        carried.blocks.admit_scroll(&no_reactions()).unwrap();
        Self {
            installed,
            carried,
            ..self
        }
    }

    fn loaded(self, cut: &Cut, downward_speed: u16) -> Self {
        let Some(load) = &cut.load else {
            return self;
        };
        let loaded = load.enter(&self.carried.blocks.screens, downward_speed);
        Self {
            installed: loaded.installed,
            carried: loaded.carried,
            ..self
        }
    }

    fn save(&mut self, name: &CheckpointName) {
        let _ = self
            .saved
            .insert(name.clone(), checkpoint(&self.installed, &self.carried));
    }
}

fn assert_ordinary_visits(label: &str, visits: &[super::Visit]) {
    assert_eq!(
        visits,
        [
            super::Visit::Pad,
            super::Visit::Blocks,
            super::Visit::Camera
        ],
        "{label}: visits"
    );
}

fn checkpoint(installed: &Installed, carried: &Carried) -> Checkpoint {
    Checkpoint {
        installed: installed.clone(),
        carried: toml::to_string(carried).unwrap(),
    }
}

struct LoadedRoom {
    installed: Installed,
    carried: Carried,
}

impl Load {
    fn enter(&self, previous: &Screens, downward_speed: u16) -> LoadedRoom {
        let next = RoomRow {
            screens: self.screens.clone(),
            heights: self.heights,
            scroll: None,
        };
        let room = next.install(Some(previous));
        LoadedRoom {
            installed: room.installed,
            carried: Carried {
                blocks: room.blocks,
                player: falling(
                    position(self.player),
                    Action::Falling,
                    types::px(Wrapping(downward_speed)),
                ),
                camera: viewport(self.camera, self.remembered),
            },
        }
    }
}

impl Expect {
    fn check(&self, label: &str, installed: &Installed, carried: &Carried) {
        assert_eq!(
            carried.player.movement.position,
            position(self.player),
            "{label}: player"
        );
        assert_eq!(
            carried.camera.position(),
            position(self.camera),
            "{label}: camera"
        );
        assert_eq!(
            carried.camera.seen(),
            position(self.remembered),
            "{label}: remembered"
        );
        let kinds = &carried.blocks.screens.kinds;
        assert_eq!(kinds[2], self.third_kind, "{label}: third kind");
        if let Some(expected) = self.touched {
            let InstalledScroll { cell, .. } =
                installed.scroll.expect("a pending touch needs a scroll");
            let actual = carried.blocks.places.iter().find_map(|place| match place {
                Place::Scroll(reaction) => Some(reaction)
                    .filter(|scroll| scroll.cell == cell)
                    .map(|scroll| scroll.touched),
                Place::Free | Place::Running(_) | Place::OtherPart | Place::HeldUntilRun => None,
            });
            assert_eq!(actual, Some(expected), "{label}: pending touch");
        }
        if let Some(kind) = self.changed_kind {
            let InstalledScroll { change, .. } =
                installed.scroll.expect("a changed screen needs a scroll");
            let index = screen_index(&carried.blocks.screens, change.screen);
            assert_eq!(kinds.get(index), Some(&kind), "{label}: changed kind");
        }
        let reserved = reserved_places(carried);
        assert_eq!(reserved, self.reserved, "{label}: reservations");
    }
}

fn vector(id: &str) -> Vector {
    let matching: Vec<Vector> = super::vectors()
        .scroll
        .into_iter()
        .filter(|row| row.id.is_named(id))
        .collect();
    assert_eq!(matching.len(), 1, "expected one scroll fixture named {id}");
    matching
        .into_iter()
        .next()
        .expect("expected one scroll fixture")
}

const EXPECTED_SCROLL_CONTACTS: [Contact; 7] = [
    Contact::Inside {
        inside: [2, 11],
        point: InsidePoint::Bottom,
    },
    Contact::Inside {
        inside: [2, 10],
        point: InsidePoint::Centre,
    },
    Contact::Inside {
        inside: [2, 9],
        point: InsidePoint::Top,
    },
    Contact::Reached {
        touch: [2, 12],
        way: ContactWay::Down,
    },
    Contact::Reached {
        touch: [2, 9],
        way: ContactWay::Look,
    },
    Contact::Reached {
        touch: [2, 12],
        way: ContactWay::Look,
    },
    Contact::Reached {
        touch: [2, 9],
        way: ContactWay::Look,
    },
];

fn floor_fit_room() -> RoomRow {
    RoomRow {
        screens: ScreenGrid {
            size: ScreensSize::new(1, 2).unwrap(),
            preset: ScreensAtStart::Preset(::std::vec::Vec::from([
                ScreenKind::Open,
                ScreenKind::Closed,
            ])),
        },
        heights: [106, 150],
        scroll: Some(PlacementRow {
            cell: [2, 9],
            screen: [0, 1],
            becomes: ScreenKind::Open,
        }),
    }
}

#[test]
fn a_floor_fit_look_reaches_the_scroll_owner_after_the_move() {
    let room = floor_fit_room();
    let RoomInstallation {
        installed,
        mut blocks,
    } = room.install(None);
    lay_floor(&mut blocks, 12);
    let start = Pair {
        x: at(40, 173).x,
        y: types::fixed(Wrapping(173), u16::MAX),
    };
    let carried = Carried {
        player: falling(start, Action::Jumping, types::fixed(Wrapping(3), 0xE401)),
        blocks,
        camera: viewport([0, 0], [40, 173]),
    };
    let body = BodySize {
        radius: xy([5, 21].map(Wrapping)),
        jumping: 19,
    };
    let report = player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)).unwrap();
    let mut receivers = Receivers::new(&installed, carried.camera, Run::Runs);
    let completed = complete(&mut receivers, Candidate { carried, report }).unwrap();
    let expected = EXPECTED_SCROLL_CONTACTS;
    check_contacts("floor fit scroll relay", &expected, &receivers.requests);
    assert_eq!(completed.blocks.screens.kinds[1], ScreenKind::Open);
}

#[test]
fn a_stand_in_keeps_the_centre_point_at_the_scrolling_cell() {
    let vector = vector("C-scroll-contact-centre");
    let InitialRoom {
        installed,
        carried: mut started,
        body,
    } = vector.start();
    let scroll = installed.scroll.unwrap().cell;
    let start = xy([9, 22]);
    started
        .blocks
        .start_placements(&[Placement::StandIn {
            cell: start,
            way: types::room_cell::StandInWay::Across,
            reach: -1,
        }])
        .unwrap();
    let carried = across(started, at(144, 355).x);
    let report = player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)).unwrap();
    assert_eq!(
        report.outcome.as_ref().unwrap().inside.get(1),
        Some(&types::InsideTouch {
            cell: scroll,
            room_cell: scroll,
            point: InsidePoint::Centre,
        })
    );
    let mut receivers = Receivers::new(&installed, carried.camera, Run::Runs);
    let finished = complete(&mut receivers, Candidate { carried, report }).unwrap();
    assert_eq!(
        receivers.requests.get(1),
        Some(&Request::Meets {
            cell: scroll,
            meeting: Meeting::Inside(InsidePoint::Centre)
        })
    );
    assert_eq!(finished.blocks.screens.kinds[2], ScreenKind::Open);
}

#[test]
fn a_scope_refusal_precedes_the_camera_on_admitted_and_held_player_visits() {
    use tilemap::{PlaceNumber, ScrollUnsupported};
    let vector = vector("C-scroll-contact-runs");
    let InitialRoom {
        installed,
        carried: started,
        body,
    } = vector.start();
    let carried = started.with_first_place(Place::OtherPart);
    for player in [PlayerVisit::Admitted(Parity::Even), PlayerVisit::Held] {
        let report = player_report(&carried, &body, player).unwrap();
        let mut receivers = Receivers::new(&installed, carried.camera, Run::Runs);
        let result = ordinary_samples(
            &mut receivers,
            Candidate {
                carried: carried.clone(),
                report,
            },
        );
        assert_eq!(
            result.as_ref().err(),
            Some(&ScrollRefusal::Unsupported(ScrollUnsupported::Place(
                PlaceNumber::new(0).unwrap()
            ))),
        );
        assert_eq!(receivers.visits, [super::Visit::Pad, super::Visit::Blocks]);
    }
    assert_eq!(carried.blocks.screens.kinds[2], ScreenKind::Closed);
}

#[test]
fn an_outside_block_request_refuses_before_camera() {
    let vector = vector("C-scroll-contact-runs");
    let InitialRoom {
        installed,
        carried,
        body,
    } = vector.start();
    let outside = xy([u16::from(carried.blocks.cells.width()), 0]);
    let report = with_last_reach(
        player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)).unwrap(),
        outside,
    );
    let mut receivers = Receivers::new(&installed, carried.camera, Run::Runs);
    let result = ordinary_samples(
        &mut receivers,
        Candidate {
            carried: carried.clone(),
            report,
        },
    );
    assert_eq!(
        result.as_ref().err(),
        Some(&ScrollRefusal::Refused(tilemap::Refused::OutsideTheRoom(
            outside
        ))),
    );
    assert_eq!(receivers.visits, [super::Visit::Pad, super::Visit::Blocks]);
    assert_eq!(carried.blocks.screens.kinds[2], ScreenKind::Closed);
}

#[test]
fn a_touch_refusal_asks_the_answered_room_cell_and_reports_the_geometric_question() {
    use player::movement::{Question, Refused};
    use types::room_cell::{
        Inside, MarkMeaning, ReactingBody, ReactingKind, ReactingMark, ReactsTo,
    };
    let vector = vector("C-scroll-touch-across-wrap");
    let InitialRoom {
        installed,
        mut carried,
        body,
    } = vector.start();
    let actual = installed.scroll.unwrap().cell;
    let block = carried.blocks.cells.get(actual).cloned().unwrap();
    let reacting = RoomCell {
        kind: CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Touches,
            body: ReactingBody::Block,
        }),
        mark: Mark::Reacting(ReactingMark {
            number: 0,
            means: MarkMeaning::Inert,
            inside: Inside::HoldsNoPlace,
        }),
        ..block
    };
    assert_ne!(carried.blocks.cells.replace(actual, reacting), None);
    assert_eq!(
        player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)),
        Err(Unplayed::Refused(Refused {
            question: Question::Touch(types::Touch {
                cell: xy([0, 23]),
                way: Way::Move(Heading::Down)
            }),
            reason: MotionRefusal::MissingTouchAnswer(actual),
        }))
    );
}

#[test]
fn a_pending_trigger_runs_while_both_player_and_camera_time_are_held() {
    let vector = vector("C-scroll-contact-held");
    let InitialRoom {
        installed,
        carried,
        body,
    } = vector.start();
    let report = player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)).unwrap();
    let mut first = Receivers::new(&installed, carried.camera, Run::Paused);
    let waiting = complete(&mut first, Candidate { carried, report }).unwrap();
    assert_eq!(waiting.blocks.screens.kinds[2], ScreenKind::Closed);

    let held_report = waiting.player.held();
    let stopped_at = waiting.camera.position();
    let mut held = Receivers {
        camera_time: camera::CameraTime::Stopped,
        ..Receivers::new(&installed, waiting.camera, Run::Runs)
    };
    let resumed = complete(
        &mut held,
        Candidate {
            carried: waiting,
            report: held_report,
        },
    )
    .unwrap();
    assert_eq!(resumed.camera.position(), stopped_at);
    assert_eq!(resumed.blocks.screens.kinds[2], ScreenKind::Open);
    assert_eq!(held.requests, []);
    assert_eq!(
        resumed
            .blocks
            .places
            .0
            .iter()
            .position(|place| place == &Place::HeldUntilRun),
        None
    );
}

#[test]
fn an_outside_wrapped_move_keeps_its_span_question() {
    use player::movement::{Question, Refused};
    use types::{GridCell, Span, SpanLength, SpanWay};

    let vector = vector("C-scroll-contact-runs");
    let InitialRoom {
        carried: started,
        body,
        ..
    } = vector.start();
    let carried = across(started, at(0, 355).x);
    let first = GridCell::new(4095, 23).unwrap();
    assert_eq!(
        player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)),
        Err(Unplayed::Refused(Refused {
            question: Question::Span {
                span: Span {
                    first,
                    way: SpanWay::Right,
                    length: SpanLength::new(2).unwrap()
                },
                cell: first,
            },
            reason: MotionRefusal::Outside,
        }))
    );
}

#[test]
fn an_unsupported_reacting_cell_refuses_at_installation_and_dispatch() {
    use tilemap::ScrollUnsupported;

    let vector = vector("C-scroll-contact-runs");
    let InitialRoom {
        installed,
        mut carried,
        body,
    } = vector.start();
    let elsewhere = xy([0, 0]);
    let at_centre = xy([8, 22]);
    let reacting = touch_reacting_air();
    carried
        .blocks
        .cells
        .get_mut(elsewhere)
        .unwrap()
        .clone_from(&reacting);
    assert_eq!(
        carried.blocks.admit_scroll(&no_reactions()),
        Err(ScrollUnsupported::Cell(elsewhere))
    );

    assert_ne!(carried.blocks.cells.replace(elsewhere, air()), None);
    assert_ne!(carried.blocks.cells.replace(at_centre, reacting), None);
    let report = player_report(&carried, &body, PlayerVisit::Admitted(Parity::Even)).unwrap();
    let mut receivers = Receivers::new(&installed, carried.camera, Run::Runs);
    let result = ordinary_samples(&mut receivers, Candidate { carried, report });
    assert_eq!(
        result.as_ref().err(),
        Some(&ScrollRefusal::Unsupported(ScrollUnsupported::Cell(
            at_centre
        ))),
    );
    assert_eq!(receivers.visits, [super::Visit::Pad, super::Visit::Blocks]);
}

fn across(carried: Carried, x: types::Fixed) -> Carried {
    let Carried {
        player,
        blocks,
        camera,
    } = carried;
    let movement = player.movement;
    let position = movement.position;
    Carried {
        player: player::State {
            movement: player::movement::Samus {
                position: Pair { x, ..position },
                ..movement
            },
            ..player
        },
        blocks,
        camera,
    }
}

fn touch_reacting_air() -> RoomCell {
    use types::room_cell::{
        Inside, MarkMeaning, ReactingBody, ReactingKind, ReactingMark, ReactsTo,
    };
    RoomCell {
        kind: CellKind::Reacting(ReactingKind {
            reacts_to: ReactsTo::Touches,
            body: ReactingBody::Air,
        }),
        mark: Mark::Reacting(ReactingMark {
            number: 0,
            means: MarkMeaning::Inert,
            inside: Inside::HoldsNoPlace,
        }),
        ..air()
    }
}

fn lay_floor(blocks: &mut tilemap::State, y: u16) {
    for x in 0..blocks.cells.width() {
        let at = Pair { x: u16::from(x), y };
        let open = blocks.cells.get(at).cloned().unwrap();
        let solid = RoomCell {
            kind: CellKind::Solid,
            ..open
        };
        assert_ne!(blocks.cells.replace(at, solid), None);
    }
}

fn start_running(carried: Carried) -> Carried {
    let Carried {
        mut blocks,
        player,
        camera,
    } = carried;
    lay_floor(&mut blocks, 24);
    Carried {
        blocks,
        player: running_player(&player),
        camera,
    }
}

fn running_player(player: &player::State) -> player::State {
    let Figure {
        pose: prior_pose,
        sprite,
    } = player.figure;
    let pose = Pose {
        action: Action::Running,
        ..prior_pose
    };
    let running = running_movement(player.movement, pose);
    let mut appearance = player.appearance;
    appearance.prepare_action(Action::Running);
    player::State {
        movement: running,
        figure: Figure { pose, sprite },
        appearance,
        last_draw_jump: player.last_draw_jump,
        travelled: player.travelled,
    }
}

fn running_movement(movement: player::movement::Samus, pose: Pose) -> player::movement::Samus {
    let player::movement::Samus { vertical, run, .. } = movement;
    player::movement::Samus {
        position: Pair {
            x: at(136, 363).x,
            y: types::fixed(Wrapping(363), u16::MAX),
        },
        pose,
        choices: Choices::starting_in(pose),
        vertical: player::movement::Vertical {
            phase: Phase::Ground,
            speed: ZERO,
            ..vertical
        },
        run: player::movement::Run {
            speed: types::fixed(Wrapping(2), 0xC000),
            dashing: Dashing::On,
            dash: MovementRules::default().dash_cap.without,
            ..run
        },
        ..movement
    }
}

#[test]
fn scroll_cuts_require_typed_visits_and_rectangular_screens() {
    for rows in [
        r#"["OS"]"#,
        "[]",
        "[[]]",
        r#"[["Open"], ["Closed", "Short"]]"#,
        r#"[["Other"]]"#,
    ] {
        let room = format!("screens = {rows}\nheights = [106, 150]");
        assert_ne!(toml::from_str::<RoomRow>(&room).err(), None, "{rows}");
    }
    let text = r#"
        id = "one"
        entries = ["OrdinaryRoomContinuation"]
        source = "constructed"
        room = { screens = [["Open"]], heights = [106, 150] }
        before = { player = [1, 2], radius = [1, 2], downward_speed = 5, camera = [0, 0], remembered = [1, 2] }
    "#;
    let cut = r#"
        [[cut]]
        player = { Admitted = "Even" }
        blocks = "Paused"
        requests = []
        expect = { player = [1, 2], third_kind = "Open", reserved = 0, camera = [0, 0], remembered = [1, 2] }
    "#;
    let parse_error = |extra: &str| toml::from_str::<Vector>(&format!("{text}{extra}")).err();
    assert_ne!(parse_error("\ncut = []"), None);
    assert_eq!(parse_error(cut), None);
    for invalid in [
        cut.replace(r#"{ Admitted = "Even" }"#, r#""Admitted""#),
        cut.replace("expect =", "other ="),
    ] {
        assert_ne!(parse_error(&invalid), None);
    }
}
