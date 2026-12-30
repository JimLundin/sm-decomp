#![cfg(test)]

use core::convert::Infallible;
use core::fmt::Debug;
use scenes::discovery::state::Cohort;
use scenes::discovery::state::MOST_DROPLETS;
use scenes::discovery::state::MOST_FRAGMENTS;

use scenes::clip;
use scenes::discovery::pulse;
use scenes::discovery::scene::{
    DiscoveryScene, DrawingRef, DropletContent, FragmentContent, PaletteRef, PictureShow,
    ShellPictures, SpriteRef, Track,
};
use scenes::discovery::state::{
    BabyMotion, Coord, DiscoveryOrder, DiscoveryState, DropletStage, Egg, FlyingFragment,
    Hatchling, Offset, PieceId, Pulse, RoomPoint, Slime, SlimeDroplet, Speed,
};
use scenes::discovery::{
    Cut, CutEnd, DiscoveryDrawing, DiscoveryReply, DiscoveryReport, DiscoveryRequest,
    DiscoveryRoom, Encounter, Figure, PictureGroup, Publication, RoomView,
};
use serde::Deserialize;
use sound::{CueId, EffectOffer};
use types::Pair;
use types::program::clip::{Clip, show};
use types::program::{Cursor, Frames, Program, Step, StepIndex};

const EIGHTH: i32 = 8_192;
const DEFAULT_CENTRE: [i32; 2] = [180, 147];
struct SoundName {
    label: &'static str,
    offer: EffectOffer,
}

const SOUND_NAMES: &[SoundName] = &[
    SoundName {
        label: "ShellBreak",
        offer: EffectOffer::usual(CueId::DiscoveryHatch),
    },
    SoundName {
        label: "BabyCry",
        offer: EffectOffer::usual(CueId::DiscoveryCry),
    },
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    scene: SceneRows,
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneRows {
    home: [i32; 2],
    closed: String,
    spent: String,
    hatch: Vec<PictureRow>,
    burst_at: u16,
    rise_at: u16,
    baby: Vec<PictureRow>,
    fragment: Vec<FragmentRow>,
    drop: Vec<DropRow>,
    splash: Vec<PictureRow>,
    shatter: String,
    cry: String,
}

#[derive(Deserialize)]
struct FragmentRow {
    x: i32,
    y: i32,
    drift: i32,
    steps: Vec<i32>,
}

#[derive(Deserialize)]
struct DropRow {
    drift: i32,
    steps: Vec<i32>,
}

#[derive(Deserialize)]
struct PictureRow {
    name: String,
    hold_frames: u16,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<String>,
    #[serde(default)]
    before: Fields,
    #[serde(default)]
    inputs: Inputs,
    after: Fields,
    row: Option<String>,
    cut: Option<u32>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum EggPhase {
    Absent,
    Closed,
    Hatching,
    Spent,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum BabyPhase {
    Absent,
    Inside,
    Rising,
    Hover,
    Following,
}

#[derive(Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Fields {
    phase: Option<EggPhase>,
    hatch_age: Option<u16>,
    baby_phase: Option<BabyPhase>,
    draw: Option<DiscoveryOrder>,
    egg: Option<String>,
    baby: Option<String>,
    x: Option<i32>,
    y: Option<i32>,
    vx: Option<i8>,
    vy: Option<i8>,
    hover: Option<u8>,
    cry: Option<u8>,
    baby_age: Option<i32>,
    slime: Option<Slime>,
    sound: Option<Vec<String>>,
    reply: Option<DiscoveryReply>,
    fragments: Option<Vec<Piece>>,
    drops: Option<Vec<Piece>>,
    room_work: Option<Vec<RoomWork>>,
    picture: Option<PictureObservation>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum RoomWork {
    Turn,
    Figures,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum MissingPicture {
    Unpublished,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Encounter,
    Room,
}

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
enum PictureObservation {
    Missing(MissingPicture),
    Published(Vec<Group>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RoomFigure {
    sprite: SpriteRef,
    anchor: Pair<i32>,
}

const ROOM_SCROLL: Pair<i32> = Pair { x: 17, y: -19 };
const ROOM_FIGURE: RoomFigure = RoomFigure {
    sprite: SpriteRef {
        drawing: DrawingRef(990),
        palette: PaletteRef(7),
    },
    anchor: Pair { x: 180, y: 147 },
};

struct SampleRoom {
    centre: Pair<i32>,
    work: Vec<RoomWork>,
}

impl DiscoveryRoom for SampleRoom {
    type Error = Infallible;
    type Figures = RoomFigure;

    fn turn(&mut self) -> Result<RoomView, Self::Error> {
        self.work.push(RoomWork::Turn);
        Ok(RoomView {
            centre: self.centre,
            scroll: ROOM_SCROLL,
        })
    }

    fn figures(&mut self) -> Self::Figures {
        self.work.push(RoomWork::Figures);
        ROOM_FIGURE
    }
}

#[derive(Debug, PartialEq, Eq)]
enum RoomFailure {
    TurnFailed,
}

#[derive(Default)]
struct FailingRoom {
    work: Vec<RoomWork>,
}

impl DiscoveryRoom for FailingRoom {
    type Error = RoomFailure;
    type Figures = ();

    fn turn(&mut self) -> Result<RoomView, Self::Error> {
        self.work.push(RoomWork::Turn);
        Err(RoomFailure::TurnFailed)
    }

    fn figures(&mut self) -> Self::Figures {
        self.work.push(RoomWork::Figures);
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Piece {
    bit: u8,
    x: i32,
    y: i32,
    age: Option<u16>,
    splash: i32,
}

impl Piece {
    fn fragment(&self) -> FlyingFragment {
        FlyingFragment {
            identity: PieceId(self.bit),
            place: point(self.x, self.y),
            steps: self.age.unwrap_or(0),
        }
    }

    fn droplet(&self, splash: &PictureShow) -> SlimeDroplet {
        SlimeDroplet {
            identity: PieceId(self.bit),
            place: point(self.x, self.y),
            stage: if self.splash < 0 {
                DropletStage::Falling {
                    steps: self.age.unwrap_or(0),
                }
            } else {
                DropletStage::Splashing {
                    show: cursor_at(splash, u16::try_from(self.splash).unwrap()),
                }
            },
        }
    }

    fn from_fragment(fragment: &FlyingFragment) -> Self {
        let PieceId(bit) = fragment.identity;
        Self {
            bit,
            x: in_eighths(fragment.place.x),
            y: in_eighths(fragment.place.y),
            age: Some(fragment.steps),
            splash: -1,
        }
    }

    fn from_droplet(droplet: &SlimeDroplet, splash_show: &PictureShow) -> Self {
        let PieceId(bit) = droplet.identity;
        Self {
            bit,
            x: in_eighths(droplet.place.x),
            y: in_eighths(droplet.place.y),
            age: match droplet.stage {
                DropletStage::Falling { steps } => Some(steps),
                DropletStage::Splashing { .. } => None,
            },
            splash: match droplet.stage {
                DropletStage::Falling { .. } => -1,
                DropletStage::Splashing { show } => i32::from(age_of(splash_show, show)),
            },
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Inputs {
    request: Option<DiscoveryRequest>,
    work: Option<CutEnd>,
    centre: Option<[i32; 2]>,
}

#[derive(Default)]
struct Names {
    sprites: Vec<String>,
}

impl Names {
    fn sprite(&mut self, name: &str) -> SpriteRef {
        let index = index_of(&mut self.sprites, name);
        SpriteRef {
            drawing: DrawingRef(index),
            palette: PaletteRef(0),
        }
    }

    fn sprite_name(&self, sprite: SpriteRef) -> String {
        let DrawingRef(drawing) = sprite.drawing;
        self.sprites
            .get(usize::from(drawing))
            .expect("a named sprite")
            .clone()
    }
}

fn named_offer(name: &str) -> EffectOffer {
    let found = SOUND_NAMES
        .iter()
        .find(|sound| sound.label == name)
        .map(|sound| sound.offer);
    assert_ne!(found, None, "unknown sound {name}");
    found.expect("a known sound")
}

fn sound_name(offer: EffectOffer) -> String {
    let found = SOUND_NAMES
        .iter()
        .find(|sound| sound.offer == offer)
        .map(|sound| sound.label.to_owned());
    assert_ne!(found, None, "unexpected offer {offer:?}");
    found.expect("a named offer")
}

fn index_of(names: &mut Vec<String>, name: &str) -> u16 {
    let index = match names.iter().position(|known| known == name) {
        Some(index) => index,
        None => {
            let fresh = names.len();
            names.push(name.to_owned());
            fresh
        }
    };
    u16::try_from(index).unwrap()
}

fn coord(eighths: i32) -> Coord {
    Coord(eighths.checked_mul(EIGHTH).unwrap())
}

fn offset(eighths: i32) -> Offset {
    Offset(eighths.checked_mul(EIGHTH).unwrap())
}

fn point_of([x, y]: [i32; 2]) -> RoomPoint {
    point(x, y)
}

fn point(x: i32, y: i32) -> RoomPoint {
    Pair {
        x: coord(x),
        y: coord(y),
    }
}

fn in_eighths(Coord(at): Coord) -> i32 {
    assert_eq!(at.checked_rem(EIGHTH), Some(0), "not a whole eighth");
    at.checked_div(EIGHTH).unwrap()
}

fn picture_step(names: &mut Names, row: &PictureRow) -> Step<Clip<SpriteRef>> {
    show(
        names.sprite(&row.name),
        Frames::new(row.hold_frames).unwrap(),
    )
}

fn picture_show(
    names: &mut Names,
    rows: &[PictureRow],
    close: Step<Clip<SpriteRef>>,
) -> PictureShow {
    let shows = rows.iter().map(|row| picture_step(names, row));
    Program(shows.chain([close]).collect())
}

fn ending(names: &mut Names, rows: &[PictureRow]) -> PictureShow {
    picture_show(names, rows, Step::End)
}

fn looping(names: &mut Names, rows: &[PictureRow]) -> PictureShow {
    picture_show(names, rows, Step::Goto(StepIndex(0)))
}

fn cursor_at(show: &PictureShow, age: u16) -> Cursor {
    clip::at_age(show, age).expect("the vector describes a showing picture")
}

fn age_of(show: &PictureShow, cursor: Cursor) -> u16 {
    clip::age(cursor, show).expect("the cursor is on one of the show's pictures")
}

fn restored_pulse(cycle: &PictureShow, age: Option<i32>) -> Pulse {
    match age {
        None | Some(-1) => Pulse::Unseen,
        Some(ticks) => u16::try_from(ticks)
            .ok()
            .and_then(|elapsed| pulse::at_age(cycle, elapsed))
            .expect("a restored pulse age lies within the cycle"),
    }
}

fn observed_pulse(cycle: &PictureShow, pulse: Pulse) -> i32 {
    match pulse {
        Pulse::Unseen => -1,
        Pulse::Showing(_) => i32::from(
            pulse::age(pulse, cycle).expect("the pulse is on one of the cycle's pictures"),
        ),
    }
}

fn track(steps: &[i32]) -> Track {
    Track::new(steps.iter().copied().map(offset).collect()).unwrap()
}

fn scene(rows: &SceneRows, names: &mut Names) -> DiscoveryScene {
    let shell = ShellPictures {
        closed: names.sprite(&rows.closed),
        hatch: ending(names, &rows.hatch),
        spent: names.sprite(&rows.spent),
        scatter_at: rows.burst_at,
        release_at: rows.rise_at,
    };
    let fragments = rows
        .fragment
        .iter()
        .enumerate()
        .map(|(index, row)| FragmentContent {
            sprite: names.sprite(&format!("Fragment{index}")),
            anchor: point(row.x, row.y),
            drift: offset(row.drift),
            track: track(&row.steps),
        })
        .collect();
    let droplets = rows
        .drop
        .iter()
        .enumerate()
        .map(|(index, row)| DropletContent {
            sprite: names.sprite(&format!("Droplet{index}")),
            drift: offset(row.drift),
            track: track(&row.steps),
        })
        .collect();
    DiscoveryScene {
        home: point_of(rows.home),
        shell,
        baby: looping(names, &rows.baby),
        fragments,
        droplets,
        splash: ending(names, &rows.splash),
        hatch_sound: named_offer(&rows.shatter),
        cry_sound: named_offer(&rows.cry),
    }
}

impl Fields {
    fn restore_egg(&self, shell: &ShellPictures) -> Egg {
        match self.phase.unwrap_or(EggPhase::Absent) {
            EggPhase::Absent => Egg::Absent,
            EggPhase::Closed => Egg::Waiting,
            EggPhase::Hatching => {
                let age = self.hatch_age.unwrap_or(0);
                Egg::Hatching {
                    age,
                    show: cursor_at(&shell.hatch, age),
                }
            }
            EggPhase::Spent => Egg::Spent,
        }
    }

    fn baby_motion(&self) -> Option<BabyMotion> {
        let velocity = Pair {
            x: Speed(self.vx.unwrap_or(0)),
            y: Speed(self.vy.unwrap_or(0)),
        };
        match self.baby_phase? {
            BabyPhase::Absent => None,
            BabyPhase::Inside => Some(BabyMotion::Inside),
            BabyPhase::Rising => Some(BabyMotion::Rising {
                vertical: velocity.y,
                slime: self.slime.unwrap_or(Slime::Clinging),
            }),
            BabyPhase::Hover => Some(BabyMotion::Hovering {
                left: self.hover.unwrap_or(0),
            }),
            BabyPhase::Following => Some(BabyMotion::Following {
                velocity,
                cry: self.cry.unwrap_or(0),
            }),
        }
    }

    fn restore_baby(&self, scene: &DiscoveryScene) -> Option<Hatchling> {
        self.baby_motion().map(|movement| Hatchling {
            place: Pair {
                x: match self.x {
                    Some(x) => coord(x),
                    None => scene.home.x,
                },
                y: match self.y {
                    Some(y) => coord(y),
                    None => scene.home.y,
                },
            },
            motion: movement,
            pulse: restored_pulse(&scene.baby, self.baby_age),
        })
    }

    fn restore(&self, scene: &DiscoveryScene) -> DiscoveryState {
        let egg = self.restore_egg(&scene.shell);
        let baby = self.restore_baby(scene);
        let fragments = self.fragments.iter().flatten().map(Piece::fragment);
        let droplets = self
            .drops
            .iter()
            .flatten()
            .map(|piece| piece.droplet(&scene.splash));
        DiscoveryState {
            egg,
            baby,
            fragments: Cohort::<FlyingFragment, MOST_FRAGMENTS>::new(fragments.collect()).unwrap(),
            droplets: Cohort::<SlimeDroplet, MOST_DROPLETS>::new(droplets.collect()).unwrap(),
            order: self.draw.unwrap_or(DiscoveryOrder::Hidden),
        }
    }
}

fn picture_of(drawings: &[DiscoveryDrawing], figure: Figure, names: &Names) -> String {
    let Some(drawing) = drawings.iter().find(|drawing| drawing.figure == figure) else {
        return "none".to_owned();
    };
    names.sprite_name(drawing.sprite)
}

const fn baby_phase(baby: Option<&Hatchling>) -> BabyPhase {
    match baby {
        None => BabyPhase::Absent,
        Some(Hatchling { motion, .. }) => match motion {
            BabyMotion::Inside => BabyPhase::Inside,
            BabyMotion::Rising { .. } => BabyPhase::Rising,
            BabyMotion::Hovering { .. } => BabyPhase::Hover,
            BabyMotion::Following { .. } => BabyPhase::Following,
        },
    }
}

const fn speeds(motion: BabyMotion) -> Pair<i8> {
    match motion {
        BabyMotion::Inside | BabyMotion::Hovering { .. } => Pair { x: 0, y: 0 },
        BabyMotion::Rising {
            vertical: Speed(y), ..
        } => Pair { x: 0, y },
        BabyMotion::Following {
            velocity: Pair {
                x: Speed(x),
                y: Speed(y),
            },
            ..
        } => Pair { x, y },
    }
}

struct CutObservation {
    report: DiscoveryReport<RoomFigure>,
    drawings: Vec<DiscoveryDrawing>,
}

const fn egg_phase(egg: Egg) -> EggPhase {
    match egg {
        Egg::Absent => EggPhase::Absent,
        Egg::Waiting => EggPhase::Closed,
        Egg::Hatching { .. } => EggPhase::Hatching,
        Egg::Spent => EggPhase::Spent,
    }
}

const fn hatch_age(egg: Egg) -> Option<u16> {
    match egg {
        Egg::Hatching { age, .. } => Some(age),
        Egg::Absent | Egg::Waiting | Egg::Spent => None,
    }
}

const fn hover_left(movement: BabyMotion) -> u8 {
    match movement {
        BabyMotion::Hovering { left } => left,
        BabyMotion::Inside | BabyMotion::Rising { .. } | BabyMotion::Following { .. } => 0,
    }
}

const fn cry_of(movement: BabyMotion) -> Option<u8> {
    match movement {
        BabyMotion::Following { cry, .. } => Some(cry),
        BabyMotion::Inside | BabyMotion::Rising { .. } | BabyMotion::Hovering { .. } => None,
    }
}

const fn slime_of(movement: BabyMotion) -> Option<Slime> {
    match movement {
        BabyMotion::Rising { slime, .. } => Some(slime),
        BabyMotion::Inside | BabyMotion::Hovering { .. } | BabyMotion::Following { .. } => None,
    }
}

fn observe(
    state: &DiscoveryState,
    observed: &CutObservation,
    scene: &DiscoveryScene,
    names: &Names,
) -> Fields {
    let CutObservation { report, drawings } = observed;
    let motion = state.baby.map(|baby| baby.motion);
    let fragments = state.fragments.as_slice().iter().map(Piece::from_fragment);
    let drops = state
        .droplets
        .as_slice()
        .iter()
        .map(|droplet| Piece::from_droplet(droplet, &scene.splash));
    Fields {
        phase: Some(egg_phase(state.egg)),
        hatch_age: hatch_age(state.egg),
        baby_phase: Some(baby_phase(state.baby.as_ref())),
        draw: Some(state.order),
        egg: Some(picture_of(drawings, Figure::Shell, names)),
        baby: Some(picture_of(drawings, Figure::Baby, names)),
        x: state.baby.map(|baby| in_eighths(baby.place.x)),
        y: state.baby.map(|baby| in_eighths(baby.place.y)),
        vx: motion.map(|movement| speeds(movement).x),
        vy: motion.map(|movement| speeds(movement).y),
        hover: motion.map(hover_left),
        cry: motion.and_then(cry_of),
        baby_age: state
            .baby
            .map(|baby| observed_pulse(&scene.baby, baby.pulse)),
        slime: motion.and_then(slime_of),
        sound: Some(report.sounds.iter().copied().map(sound_name).collect()),
        reply: Some(report.reply),
        fragments: Some(fragments.collect()),
        drops: Some(drops.collect()),
        room_work: None,
        picture: None,
    }
}

fn mismatches(expected: &Fields, observed: &Fields) -> Vec<String> {
    phase_mismatches(expected, observed)
        .into_iter()
        .chain(motion_mismatches(expected, observed))
        .chain(report_mismatches(expected, observed))
        .flatten()
        .collect()
}

fn phase_mismatches(expected: &Fields, observed: &Fields) -> [Option<String>; 7] {
    [
        mismatch("phase", expected.phase.as_ref(), observed.phase.as_ref()),
        mismatch(
            "hatch_age",
            expected.hatch_age.as_ref(),
            observed.hatch_age.as_ref(),
        ),
        mismatch(
            "baby_phase",
            expected.baby_phase.as_ref(),
            observed.baby_phase.as_ref(),
        ),
        mismatch("draw", expected.draw.as_ref(), observed.draw.as_ref()),
        mismatch("egg", expected.egg.as_ref(), observed.egg.as_ref()),
        mismatch("baby", expected.baby.as_ref(), observed.baby.as_ref()),
        mismatch("x", expected.x.as_ref(), observed.x.as_ref()),
    ]
}

fn motion_mismatches(expected: &Fields, observed: &Fields) -> [Option<String>; 7] {
    [
        mismatch("y", expected.y.as_ref(), observed.y.as_ref()),
        mismatch("vx", expected.vx.as_ref(), observed.vx.as_ref()),
        mismatch("vy", expected.vy.as_ref(), observed.vy.as_ref()),
        mismatch("hover", expected.hover.as_ref(), observed.hover.as_ref()),
        mismatch("cry", expected.cry.as_ref(), observed.cry.as_ref()),
        mismatch(
            "baby_age",
            expected.baby_age.as_ref(),
            observed.baby_age.as_ref(),
        ),
        mismatch("slime", expected.slime.as_ref(), observed.slime.as_ref()),
    ]
}

fn report_mismatches(expected: &Fields, observed: &Fields) -> [Option<String>; 6] {
    [
        mismatch("sound", expected.sound.as_ref(), observed.sound.as_ref()),
        mismatch("reply", expected.reply.as_ref(), observed.reply.as_ref()),
        mismatch(
            "fragments",
            expected.fragments.as_ref(),
            observed.fragments.as_ref(),
        ),
        mismatch("drops", expected.drops.as_ref(), observed.drops.as_ref()),
        mismatch(
            "room_work",
            expected.room_work.as_ref(),
            observed.room_work.as_ref(),
        ),
        mismatch(
            "picture",
            expected.picture.as_ref(),
            observed.picture.as_ref(),
        ),
    ]
}

fn mismatch<T: PartialEq + Debug>(
    field: &str,
    expected: Option<&T>,
    observed: Option<&T>,
) -> Option<String> {
    if expected.is_some() && expected != observed {
        Some(format!("{field}: expected {expected:?}, got {observed:?}"))
    } else {
        None
    }
}

struct CutInputs {
    room: SampleRoom,
    cut: Cut,
}

impl Inputs {
    fn for_cut(&self) -> CutInputs {
        let [x, y] = self.centre.unwrap_or(DEFAULT_CENTRE);
        let request = self.request;
        let end = self.work.unwrap_or(CutEnd::Finished);
        CutInputs {
            room: SampleRoom {
                centre: Pair { x, y },
                work: Vec::new(),
            },
            cut: Cut { request, end },
        }
    }
}

fn quiet<F>(state: DiscoveryState) -> DiscoveryReport<F> {
    DiscoveryReport {
        state,
        sounds: Vec::new(),
        reply: DiscoveryReply::Playing,
        picture: Publication::Unpublished,
    }
}

fn picture_observation(
    picture: &Publication<RoomFigure>,
    drawings: &[DiscoveryDrawing],
) -> PictureObservation {
    match picture {
        Publication::Unpublished => PictureObservation::Missing(MissingPicture::Unpublished),
        Publication::Empty => PictureObservation::Published(Vec::new()),
        Publication::Visible { scroll, groups } => {
            assert_eq!(scroll, &ROOM_SCROLL);
            PictureObservation::Published(
                groups
                    .iter()
                    .map(|group| match group {
                        PictureGroup::Encounter(figures) => {
                            assert_eq!(figures, drawings);
                            Group::Encounter
                        }
                        PictureGroup::Room(figures) => {
                            assert_eq!(figures, &ROOM_FIGURE);
                            Group::Room
                        }
                    })
                    .collect(),
            )
        }
    }
}

fn play_cut(
    vector: &Vector,
    encounter: &Encounter,
    state: &DiscoveryState,
    names: &Names,
) -> Fields {
    let CutInputs { mut room, cut } = vector.inputs.for_cut();
    let report = encounter.step(state, &mut room, cut).unwrap();
    let drawings = encounter.drawings(&report.state);
    let observation = CutObservation { report, drawings };
    let fields = observe(
        &observation.report.state,
        &observation,
        &encounter.scene,
        names,
    );
    Fields {
        picture: Some(picture_observation(
            &observation.report.picture,
            &observation.drawings,
        )),
        room_work: Some(room.work),
        ..fields
    }
}

fn run_constructed(vector: &Vector, encounter: &Encounter, names: &Names) -> Vec<String> {
    let state = vector.before.restore(&encounter.scene);
    let egg_mismatch = vector
        .before
        .egg
        .as_deref()
        .and_then(|egg| restored_egg_mismatch(egg, &encounter.drawings(&state), names));
    let observed = play_cut(vector, encounter, &state, names);
    egg_mismatch
        .into_iter()
        .chain(mismatches(&vector.after, &observed))
        .collect()
}

fn restored_egg_mismatch(
    egg: &str,
    drawings: &[DiscoveryDrawing],
    names: &Names,
) -> Option<String> {
    let shown = picture_of(drawings, Figure::Shell, names);
    if shown == egg {
        None
    } else {
        Some(format!(
            "before egg: restored state shows {shown}, not {egg}"
        ))
    }
}

fn room_replay(id: &str) -> &str {
    let found = match id {
        "R-placement" => Some("C-start"),
        "R-first-draw" => Some("C-boundary"),
        "R-order-zero" => Some("C-follow-equal"),
        "R-page-cue" => Some("C-page-cue"),
        "R-return-start" => Some("C-lag"),
        "R-hide" => Some("C-hide"),
        "R-after-hide" => Some("C-absent"),
        _ => None,
    };
    assert_ne!(found, None, "no constructed room replay for {id}");
    found.expect("no constructed room replay for")
}

fn picture_at_age(rows: &[PictureRow], age: u16) -> Option<&str> {
    rows.iter()
        .try_fold(0_u16, |before, row| shown_through(age, before, row))
        .err()
}

fn shown_through(age: u16, before: u16, row: &PictureRow) -> Result<u16, &str> {
    let after = before.checked_add(row.hold_frames).unwrap();
    if age < after {
        Err(row.name.as_str())
    } else {
        Ok(after)
    }
}

fn check_recorded_shape(vector: &Vector) {
    assert_ne!(vector.row, None, "a recorded vector names its cut");
    assert_ne!(vector.cut, None, "a recorded vector names its cut");
    assert_eq!(
        vector.before,
        Fields::default(),
        "a recorded vector restores nothing"
    );
}

fn recorded_observation(vector: &Vector) -> Fields {
    Fields {
        baby_phase: vector
            .after
            .baby_phase
            .or_else(|| implied_baby_phase(&vector.after)),
        ..vector.after.clone()
    }
}

fn run_recorded(
    vector: &Vector,
    encounter: &Encounter,
    names: &Names,
    file: &VectorFile,
) -> Vec<String> {
    check_recorded_shape(vector);
    let state = recorded_observation(vector).restore(&encounter.scene);
    let saved = toml::to_string(&state).unwrap();
    let reloaded: DiscoveryState = toml::from_str(&saved).unwrap();
    let reload = if reloaded == state {
        None
    } else {
        Some("the saved snapshot reloads differently".to_owned())
    };
    let observed = observe(
        &reloaded,
        &CutObservation {
            report: quiet(reloaded.clone()),
            drawings: encounter.drawings(&reloaded),
        },
        &encounter.scene,
        names,
    );
    let pulse = pulse_mismatch(vector, &file.scene, &observed);
    let expected = vector.after.clone();
    let differences = if expected.room_work.is_some() || expected.picture.is_some() {
        let played = replayed(vector, &file.vector, encounter, names);
        supplemented_mismatches(&expected, played, observed)
    } else {
        snapshot_mismatches(expected, &observed)
    };
    reload.into_iter().chain(pulse).chain(differences).collect()
}

fn pulse_mismatch(vector: &Vector, rows: &SceneRows, observed: &Fields) -> Option<String> {
    let age = vector
        .after
        .baby_age
        .and_then(|age| u16::try_from(age).ok())?;
    let witnessed = picture_at_age(&rows.baby, age);
    if observed.baby.as_deref() == witnessed {
        None
    } else {
        Some(format!(
            "baby: pulse age {age} shows {:?}, the content gives {witnessed:?}",
            observed.baby
        ))
    }
}

fn replayed(vector: &Vector, vectors: &[Vector], encounter: &Encounter, names: &Names) -> Fields {
    let replay = vectors
        .iter()
        .find(|row| row.id == room_replay(&vector.id))
        .unwrap();
    let before = replay.before.restore(&encounter.scene);
    play_cut(replay, encounter, &before, names)
}

fn supplemented_mismatches(expected: &Fields, played: Fields, observed: Fields) -> Vec<String> {
    let supplemented = Fields {
        room_work: played.room_work,
        picture: played.picture,
        sound: played.sound,
        reply: played.reply,
        ..observed
    };
    mismatches(expected, &supplemented)
}

fn snapshot_mismatches(expected: Fields, observed: &Fields) -> Vec<String> {
    let snapshot_only = Fields {
        sound: None,
        reply: None,
        ..expected
    };
    mismatches(&snapshot_only, observed)
}

fn implied_baby_phase(observed: &Fields) -> Option<BabyPhase> {
    if observed.cry.is_some() || observed.vx.is_some() {
        Some(BabyPhase::Following)
    } else if observed.slime.is_some() || observed.vy.is_some() {
        Some(BabyPhase::Rising)
    } else if observed.x.is_some() || observed.y.is_some() || observed.baby_age.is_some() {
        Some(BabyPhase::Inside)
    } else {
        None
    }
}

struct DiscoveryVectors {
    file: VectorFile,
    encounter: Encounter,
    names: Names,
}

fn load() -> DiscoveryVectors {
    let file: VectorFile = vector_file::load("screens-discovery").expect("the vector file reads");
    let mut names = Names::default();
    let encounter = Encounter::new(scene(&file.scene, &mut names));
    DiscoveryVectors {
        file,
        encounter,
        names,
    }
}

#[test]
fn every_vector_passes() {
    let loaded = load();
    let _ = vector_file::check_cases(
        loaded
            .file
            .vector
            .iter()
            .map(|vector| checked_case(vector, &loaded)),
    )
    .expect("every vector case passes");
}

fn checked_case(vector: &Vector, loaded: &DiscoveryVectors) -> Result<(), String> {
    let DiscoveryVectors {
        file,
        encounter,
        names,
    } = loaded;
    let differences = match vector.source {
        Source::Constructed => run_constructed(vector, encounter, names),
        Source::Recorded => run_recorded(vector, encounter, names, file),
    };
    vector_file::case_result(&vector.id, &differences)
}

const fn finished_cut(request: Option<DiscoveryRequest>) -> Cut {
    Cut {
        request,
        end: CutEnd::Finished,
    }
}

#[test]
fn an_unfinished_finish_request_does_not_carry_into_the_next_cut() {
    let DiscoveryVectors {
        file, encounter, ..
    } = load();
    let vector = file
        .vector
        .iter()
        .find(|row| row.id == "C-unfinished-finish")
        .unwrap();
    let before = vector.before.restore(&encounter.scene);
    let CutInputs { mut room, cut } = vector.inputs.for_cut();

    assert_eq!(
        encounter.step(&before, &mut room, cut).unwrap(),
        quiet(before.clone())
    );
    assert_eq!(room.work, []);

    let resumed = encounter
        .step(&before, &mut room, finished_cut(None))
        .unwrap();
    assert_eq!(resumed.state.egg, Egg::Spent);
    assert_eq!(resumed.sounds, [encounter.scene.cry_sound]);
    assert_eq!(resumed.reply, DiscoveryReply::Playing);
    assert_ne!(resumed.picture, Publication::Unpublished);
    assert_ne!(resumed.picture, Publication::Empty);
    assert_eq!(room.work, [RoomWork::Turn, RoomWork::Figures]);

    room.work.clear();
    let finish = finished_cut(Some(DiscoveryRequest::FinishDiscovery));
    let finished = encounter.step(&resumed.state, &mut room, finish).unwrap();
    assert_eq!(finished.picture, Publication::Empty);
    assert_eq!(finished.state, DiscoveryState::dormant());
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn failed_finished_start_preserves_the_incoming_snapshot() {
    let DiscoveryVectors { encounter, .. } = load();
    let before = DiscoveryState::dormant();
    let mut room = FailingRoom::default();

    let result = encounter.step(
        &before,
        &mut room,
        Cut {
            request: Some(DiscoveryRequest::StartDiscovery),
            end: CutEnd::Finished,
        },
    );
    assert_eq!(result, Err(RoomFailure::TurnFailed));
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn failed_last_room_turn_keeps_the_encounter_visible() {
    let DiscoveryVectors {
        file, encounter, ..
    } = load();
    let vector = file.vector.iter().find(|row| row.id == "C-hide").unwrap();
    let before = vector.before.restore(&encounter.scene);
    let mut room = FailingRoom::default();

    let result = encounter.step(
        &before,
        &mut room,
        Cut {
            request: Some(DiscoveryRequest::FinishDiscovery),
            end: CutEnd::Finished,
        },
    );
    assert_eq!(result, Err(RoomFailure::TurnFailed));
    assert_ne!(before.order, DiscoveryOrder::Hidden);
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn interrupted_room_query_reads_carried_visibility() {
    let DiscoveryVectors { encounter, .. } = load();
    let state = DiscoveryState::dormant();
    let mut room = SampleRoom {
        centre: ROOM_FIGURE.anchor,
        work: Vec::new(),
    };
    assert_eq!(state.order, DiscoveryOrder::Hidden);

    let placed = encounter
        .step(
            &state,
            &mut room,
            Cut {
                request: Some(DiscoveryRequest::StartDiscovery),
                end: CutEnd::Unfinished,
            },
        )
        .unwrap();
    assert_eq!(placed, quiet(placed.state.clone()));
    assert_ne!(placed.state.order, DiscoveryOrder::Hidden);
    assert_eq!(room.work, []);

    let finished = encounter
        .step(
            &placed.state,
            &mut room,
            Cut {
                request: Some(DiscoveryRequest::FinishDiscovery),
                end: CutEnd::Finished,
            },
        )
        .unwrap();
    assert_eq!(finished.picture, Publication::Empty);
    assert_eq!(finished.state.order, DiscoveryOrder::Hidden);
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn a_restored_pulse_age_stays_within_the_cycle() {
    let DiscoveryVectors {
        file,
        encounter,
        names,
    } = load();
    let cycle = &encounter.scene.baby;
    let length = file
        .scene
        .baby
        .iter()
        .map(|row| row.hold_frames)
        .sum::<u16>();
    for age in [0, 9, 10, 39] {
        let restored = pulse::at_age(cycle, age).expect("an age within the cycle restores");
        assert_eq!(pulse::age(restored, cycle), Some(age));
        assert_eq!(
            pulse::picture(restored, cycle).map(|sprite| names.sprite_name(sprite)),
            picture_at_age(&file.scene.baby, age).map(str::to_owned)
        );
    }
    assert_eq!(pulse::at_age(cycle, length), None);
    assert_eq!(pulse::at_age(cycle, u16::MAX), None);
}

#[test]
fn every_vector_names_an_entry() {
    let DiscoveryVectors { file, .. } = load();
    for vector in &file.vector {
        assert_ne!(vector.entries.len(), 0, "{} names no entry", vector.id);
    }
}

fn is_constructed_for(vector: &Vector, name: &String) -> bool {
    vector.source == Source::Constructed && vector.entries.contains(name)
}

#[test]
fn every_entry_a_vector_names_has_a_constructed_one() {
    let DiscoveryVectors { file, .. } = load();
    for name in file.vector.iter().flat_map(|vector| &vector.entries) {
        let constructed = file
            .vector
            .iter()
            .position(|vector| is_constructed_for(vector, name));
        assert_ne!(constructed, None, "{name} has no constructed vector");
    }
}
