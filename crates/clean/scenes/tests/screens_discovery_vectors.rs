#![cfg(test)]

use core::convert::Infallible;

use scenes::clip;
use scenes::discovery::pulse;
use scenes::discovery::scene::{
    DiscoveryScene, DrawingRef, DropletContent, FragmentContent, PaletteRef, PictureShow,
    ShellPictures, SoundOffer, SoundRef, SpriteRef, Track,
};
use scenes::discovery::state::{
    BabyMotion, Coord, DiscoveryOrder, DiscoveryState, DropletStage, Droplets, Egg, FlyingFragment,
    Fragments, Hatchling, Offset, PieceId, Pulse, RoomPoint, Slime, SlimeDroplet, Speed,
};
use scenes::discovery::{
    Cut, CutEnd, DiscoveryDrawing, DiscoveryReply, DiscoveryReport, DiscoveryRequest,
    DiscoveryRoom, Encounter, Figure, PictureGroup, Publication, RoomView,
};
use serde::Deserialize;
use types::program::clip::{Clip, show};
use types::program::{Cursor, Frames, Program, Step, StepIndex};
use types::{Pair, QueueAllowance};

const EIGHTH: i32 = 8_192;
const DEFAULT_CENTRE: [i32; 2] = [180, 147];
const SAMPLE_ALLOWANCE: u16 = 6;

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
    hatch: Vec<(String, u16)>,
    burst_at: u16,
    rise_at: u16,
    baby: Vec<(String, u16)>,
    fragment: Vec<(i32, i32, i32, Vec<i32>)>,
    drop: Vec<(i32, Vec<i32>)>,
    splash: Vec<(String, u16)>,
    shatter: String,
    cry: String,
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

#[derive(Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Fields {
    phase: Option<String>,
    hatch_age: Option<u16>,
    baby_phase: Option<String>,
    draw: Option<String>,
    egg: Option<String>,
    baby: Option<String>,
    x: Option<i32>,
    y: Option<i32>,
    vx: Option<i8>,
    vy: Option<i8>,
    hover: Option<u8>,
    cry: Option<u8>,
    baby_age: Option<i32>,
    drops_shed: Option<bool>,
    sound: Option<Vec<String>>,
    cue: Option<bool>,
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
struct RoomFailure(&'static str);

#[derive(Default)]
struct FailingRoom {
    work: Vec<RoomWork>,
}

impl DiscoveryRoom for FailingRoom {
    type Error = RoomFailure;
    type Figures = ();

    fn turn(&mut self) -> Result<RoomView, Self::Error> {
        self.work.push(RoomWork::Turn);
        Err(RoomFailure("room turn failed"))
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

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Inputs {
    start: Option<bool>,
    finish: Option<bool>,
    finished: Option<bool>,
    centre: Option<[i32; 2]>,
}

#[derive(Default)]
struct Names {
    sprites: Vec<String>,
    sounds: Vec<String>,
}

impl Names {
    fn sprite(&mut self, name: &str) -> SpriteRef {
        let index = index_of(&mut self.sprites, name);
        SpriteRef {
            drawing: DrawingRef(index),
            palette: PaletteRef(0),
        }
    }

    fn sound(&mut self, name: &str) -> SoundOffer {
        SoundOffer {
            sound: SoundRef(index_of(&mut self.sounds, name)),
            allowance: QueueAllowance(SAMPLE_ALLOWANCE),
        }
    }

    fn sprite_name(&self, sprite: SpriteRef) -> String {
        self.sprites[usize::from(sprite.drawing.0)].clone()
    }

    fn sound_name(&self, offer: SoundOffer) -> String {
        assert_eq!(offer.allowance, QueueAllowance(SAMPLE_ALLOWANCE));
        self.sounds[usize::from(offer.sound.0)].clone()
    }
}

fn index_of(names: &mut Vec<String>, name: &str) -> u16 {
    let index = names
        .iter()
        .position(|known| known == name)
        .unwrap_or(names.len());
    if index == names.len() {
        names.push(name.to_owned());
    }
    u16::try_from(index).unwrap()
}

fn coord(eighths: i32) -> Coord {
    Coord(eighths.checked_mul(EIGHTH).unwrap())
}

fn offset(eighths: i32) -> Offset {
    Offset(eighths.checked_mul(EIGHTH).unwrap())
}

fn point(x: i32, y: i32) -> RoomPoint {
    Pair {
        x: coord(x),
        y: coord(y),
    }
}

fn in_eighths(at: Coord) -> i32 {
    assert_eq!(at.0.checked_rem(EIGHTH), Some(0), "not a whole eighth");
    at.0.checked_div(EIGHTH).unwrap()
}

fn picture_show(
    names: &mut Names,
    rows: &[(String, u16)],
    close: Step<Clip<SpriteRef>>,
) -> PictureShow {
    let shows = rows
        .iter()
        .map(|(name, hold)| show(names.sprite(name), Frames::new(*hold).unwrap()));
    Program(shows.chain([close]).collect())
}

fn ending(names: &mut Names, rows: &[(String, u16)]) -> PictureShow {
    picture_show(names, rows, Step::End)
}

fn looping(names: &mut Names, rows: &[(String, u16)]) -> PictureShow {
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
        Some(age) => u16::try_from(age)
            .ok()
            .and_then(|age| pulse::at_age(cycle, age))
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
    let fragments = (0..)
        .zip(&rows.fragment)
        .map(|(index, (x, y, drift, steps)): (u8, _)| FragmentContent {
            sprite: names.sprite(&format!("Fragment{index}")),
            anchor: point(*x, *y),
            drift: offset(*drift),
            track: track(steps),
        })
        .collect();
    let droplets = (0..)
        .zip(&rows.drop)
        .map(|(index, (drift, steps)): (u8, _)| DropletContent {
            sprite: names.sprite(&format!("Droplet{index}")),
            drift: offset(*drift),
            track: track(steps),
        })
        .collect();
    DiscoveryScene {
        home: point(rows.home[0], rows.home[1]),
        shell,
        baby: looping(names, &rows.baby),
        fragments,
        droplets,
        splash: ending(names, &rows.splash),
        hatch_sound: names.sound(&rows.shatter),
        cry_sound: names.sound(&rows.cry),
    }
}

fn restore(fields: &Fields, scene: &DiscoveryScene) -> DiscoveryState {
    let home = scene.home;
    let egg = match fields.phase.as_deref() {
        None | Some("absent") => Egg::Absent,
        Some("closed") => Egg::Waiting,
        Some("hatching") => {
            let age = fields.hatch_age.unwrap_or(0);
            Egg::Hatching {
                age,
                show: cursor_at(&scene.shell.hatch, age),
            }
        }
        Some("spent") => Egg::Spent,
        Some(other) => panic!("unknown egg phase {other}"),
    };
    let velocity = Pair {
        x: Speed(fields.vx.unwrap_or(0)),
        y: Speed(fields.vy.unwrap_or(0)),
    };
    let motion = match fields.baby_phase.as_deref() {
        None | Some("absent") => None,
        Some("inside") => Some(BabyMotion::Inside),
        Some("rising") => Some(BabyMotion::Rising {
            vertical: velocity.y,
            slime: if fields.drops_shed == Some(true) {
                Slime::Shed
            } else {
                Slime::Clinging
            },
        }),
        Some("hover") => Some(BabyMotion::Hovering {
            left: fields.hover.unwrap_or(0),
        }),
        Some("following") => Some(BabyMotion::Following {
            velocity,
            cry: fields.cry.unwrap_or(0),
        }),
        Some(other) => panic!("unknown baby phase {other}"),
    };
    let baby = motion.map(|motion| {
        let mut place = home;
        if let Some(x) = fields.x {
            place.x = coord(x);
        }
        if let Some(y) = fields.y {
            place.y = coord(y);
        }
        Hatchling {
            place,
            motion,
            pulse: restored_pulse(&scene.baby, fields.baby_age),
        }
    });
    let fragments = fields
        .fragments
        .iter()
        .flatten()
        .map(|piece| FlyingFragment {
            identity: PieceId(piece.bit),
            place: point(piece.x, piece.y),
            steps: piece.age.unwrap_or(0),
        });
    let droplets = fields.drops.iter().flatten().map(|piece| SlimeDroplet {
        identity: PieceId(piece.bit),
        place: point(piece.x, piece.y),
        stage: if piece.splash < 0 {
            DropletStage::Falling {
                steps: piece.age.unwrap_or(0),
            }
        } else {
            DropletStage::Splashing {
                show: cursor_at(&scene.splash, u16::try_from(piece.splash).unwrap()),
            }
        },
    });
    DiscoveryState {
        egg,
        baby,
        fragments: Fragments::new(fragments.collect()).unwrap(),
        droplets: Droplets::new(droplets.collect()).unwrap(),
        order: match fields.draw.as_deref() {
            None | Some("Hidden") => DiscoveryOrder::Hidden,
            Some("SceneFirst") => DiscoveryOrder::SceneFirst,
            Some("SamusFirst") => DiscoveryOrder::SamusFirst,
            Some(other) => panic!("unknown draw order {other}"),
        },
    }
}

fn picture_of(drawings: &[DiscoveryDrawing], figure: Figure, names: &Names) -> String {
    let Some(drawing) = drawings.iter().find(|drawing| drawing.figure == figure) else {
        return "none".to_owned();
    };
    names.sprite_name(drawing.sprite)
}

const fn baby_phase(baby: Option<&Hatchling>) -> &'static str {
    match baby {
        None => "absent",
        Some(Hatchling { motion, .. }) => match motion {
            BabyMotion::Inside => "inside",
            BabyMotion::Rising { .. } => "rising",
            BabyMotion::Hovering { .. } => "hover",
            BabyMotion::Following { .. } => "following",
        },
    }
}

const fn speeds(motion: BabyMotion) -> (i8, i8) {
    match motion {
        BabyMotion::Inside | BabyMotion::Hovering { .. } => (0, 0),
        BabyMotion::Rising { vertical, .. } => (0, vertical.0),
        BabyMotion::Following { velocity, .. } => (velocity.x.0, velocity.y.0),
    }
}

fn observe(
    state: &DiscoveryState,
    observed: (&DiscoveryReport<RoomFigure>, &[DiscoveryDrawing]),
    scene: &DiscoveryScene,
    names: &Names,
) -> Fields {
    let (report, drawings) = observed;
    let motion = state.baby.map(|baby| baby.motion);
    let fragments = state.fragments.as_slice().iter().map(|fragment| Piece {
        bit: fragment.identity.0,
        x: in_eighths(fragment.place.x),
        y: in_eighths(fragment.place.y),
        age: Some(fragment.steps),
        splash: -1,
    });
    let drops = state.droplets.as_slice().iter().map(|droplet| {
        let (age, splash) = match droplet.stage {
            DropletStage::Falling { steps } => (Some(steps), -1),
            DropletStage::Splashing { show } => (None, i32::from(age_of(&scene.splash, show))),
        };
        Piece {
            bit: droplet.identity.0,
            x: in_eighths(droplet.place.x),
            y: in_eighths(droplet.place.y),
            age,
            splash,
        }
    });
    Fields {
        phase: Some(
            match state.egg {
                Egg::Absent => "absent",
                Egg::Waiting => "closed",
                Egg::Hatching { .. } => "hatching",
                Egg::Spent => "spent",
            }
            .to_owned(),
        ),
        hatch_age: match state.egg {
            Egg::Hatching { age, .. } => Some(age),
            Egg::Absent | Egg::Waiting | Egg::Spent => None,
        },
        baby_phase: Some(baby_phase(state.baby.as_ref()).to_owned()),
        draw: Some(format!("{:?}", state.order)),
        egg: Some(picture_of(drawings, Figure::Shell, names)),
        baby: Some(picture_of(drawings, Figure::Baby, names)),
        x: state.baby.map(|baby| in_eighths(baby.place.x)),
        y: state.baby.map(|baby| in_eighths(baby.place.y)),
        vx: motion.map(|motion| speeds(motion).0),
        vy: motion.map(|motion| speeds(motion).1),
        hover: motion.map(|motion| match motion {
            BabyMotion::Hovering { left } => left,
            BabyMotion::Inside | BabyMotion::Rising { .. } | BabyMotion::Following { .. } => 0,
        }),
        cry: match motion {
            Some(BabyMotion::Following { cry, .. }) => Some(cry),
            _ => None,
        },
        baby_age: state
            .baby
            .map(|baby| observed_pulse(&scene.baby, baby.pulse)),
        drops_shed: match motion {
            Some(BabyMotion::Rising { slime, .. }) => Some(slime == Slime::Shed),
            _ => None,
        },
        sound: Some(
            report
                .sounds
                .iter()
                .map(|offer| names.sound_name(*offer))
                .collect(),
        ),
        cue: Some(report.reply == DiscoveryReply::ReadyForPageThree),
        fragments: Some(fragments.collect()),
        drops: Some(drops.collect()),
        room_work: None,
        picture: None,
    }
}

fn mismatches(expected: &Fields, observed: &Fields) -> Vec<String> {
    let mut found = Vec::new();
    macro_rules! compare {
    ($($field:ident),*) => {$(
        if expected.$field.is_some() && expected.$field != observed.$field {
            found.push(format!(
                "{}: expected {:?}, got {:?}",
                stringify!($field),
                expected.$field,
                observed.$field
            ));
        }
    )*};
}
    compare!(
        phase, hatch_age, baby_phase, draw, egg, baby, x, y, vx, vy, hover, cry, baby_age,
        drops_shed, sound, cue, fragments, drops, room_work, picture
    );
    found
}

fn inputs(inputs: &Inputs) -> (Pair<i32>, Option<DiscoveryRequest>, CutEnd) {
    let centre = inputs.centre.unwrap_or(DEFAULT_CENTRE);
    let request = match (inputs.start == Some(true), inputs.finish == Some(true)) {
        (false, false) => None,
        (true, false) => Some(DiscoveryRequest::StartDiscovery),
        (false, true) => Some(DiscoveryRequest::FinishDiscovery),
        (true, true) => panic!("a frame starts or finishes the discovery, not both"),
    };
    let cut = if inputs.finished == Some(false) {
        CutEnd::Unfinished
    } else {
        CutEnd::Finished
    };
    (
        Pair {
            x: centre[0],
            y: centre[1],
        },
        request,
        cut,
    )
}

fn quiet<F>() -> DiscoveryReport<F> {
    DiscoveryReport {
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
            assert_eq!(*scroll, ROOM_SCROLL);
            PictureObservation::Published(
                groups
                    .iter()
                    .map(|group| match group {
                        PictureGroup::Encounter(figures) => {
                            assert_eq!(figures, drawings);
                            Group::Encounter
                        }
                        PictureGroup::Room(figures) => {
                            assert_eq!(*figures, ROOM_FIGURE);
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
    state: &mut DiscoveryState,
    names: &Names,
) -> Fields {
    let (centre, request, cut) = inputs(&vector.inputs);
    let mut room = SampleRoom {
        centre,
        work: Vec::new(),
    };
    let report = encounter
        .step(state, &mut room, Cut { request, end: cut })
        .unwrap();
    let drawings = encounter.drawings(state);
    let mut fields = observe(state, (&report, &drawings), &encounter.scene, names);
    fields.picture = Some(picture_observation(&report.picture, &drawings));
    fields.room_work = Some(room.work);
    fields
}

fn run_constructed(vector: &Vector, encounter: &Encounter, names: &Names) -> Vec<String> {
    let mut state = restore(&vector.before, &encounter.scene);
    let mut found = Vec::new();
    if let Some(egg) = &vector.before.egg {
        let shown = picture_of(&encounter.drawings(&state), Figure::Shell, names);
        if &shown != egg {
            found.push(format!(
                "before egg: restored state shows {shown}, not {egg}"
            ));
        }
    }
    make_legacy_encounter_visible(vector, &mut state);
    let observed = play_cut(vector, encounter, &mut state, names);
    found.extend(mismatches(&vector.after, &observed));
    found
}

fn make_legacy_encounter_visible(vector: &Vector, state: &mut DiscoveryState) {
    if vector.before.draw.is_none() && state.egg != Egg::Absent {
        state.order = DiscoveryOrder::SceneFirst;
    }
}

fn room_replay(id: &str) -> &str {
    match id {
        "R-placement" => "C-start",
        "R-first-draw" => "C-boundary",
        "R-order-zero" => "C-follow-equal",
        "R-page-cue" => "C-page-cue",
        "R-return-start" => "C-lag",
        "R-hide" => "C-hide",
        "R-after-hide" => "C-absent",
        _ => panic!("no constructed room replay for {id}"),
    }
}

fn picture_at_age(rows: &[(String, u16)], age: u16) -> Option<&str> {
    let mut before = 0_u16;
    rows.iter().find_map(|(name, hold)| {
        before = before.checked_add(*hold).unwrap();
        if age < before {
            Some(name.as_str())
        } else {
            None
        }
    })
}

fn run_recorded(
    vector: &Vector,
    encounter: &Encounter,
    names: &Names,
    file: &VectorFile,
) -> Vec<String> {
    let (rows, vectors) = (&file.scene, file.vector.as_slice());
    assert!(
        vector.row.is_some() && vector.cut.is_some(),
        "a recorded vector names its cut"
    );
    assert_eq!(
        vector.before,
        Fields::default(),
        "a recorded vector restores nothing"
    );
    let observation = Fields {
        baby_phase: vector
            .after
            .baby_phase
            .clone()
            .or_else(|| implied_baby_phase(&vector.after)),
        ..vector.after.clone()
    };
    let state = restore(&observation, &encounter.scene);
    let saved = toml::to_string(&state).unwrap();
    let reloaded: DiscoveryState = toml::from_str(&saved).unwrap();
    let mut found = Vec::new();
    if reloaded != state {
        found.push("the saved snapshot reloads differently".to_owned());
    }
    let mut observed = observe(
        &reloaded,
        (&quiet(), &encounter.drawings(&reloaded)),
        &encounter.scene,
        names,
    );
    if let Some(age) = vector
        .after
        .baby_age
        .and_then(|age| u16::try_from(age).ok())
    {
        let witnessed = picture_at_age(&rows.baby, age);
        if observed.baby.as_deref() != witnessed {
            found.push(format!(
                "baby: pulse age {age} shows {:?}, the content gives {witnessed:?}",
                observed.baby
            ));
        }
    }
    let mut expected = vector.after.clone();
    if vector.after.room_work.is_some() || vector.after.picture.is_some() {
        let replay = vectors
            .iter()
            .find(|row| row.id == room_replay(&vector.id))
            .unwrap();
        let mut before = restore(&replay.before, &encounter.scene);
        make_legacy_encounter_visible(replay, &mut before);
        let played = play_cut(replay, encounter, &mut before, names);
        observed.room_work = played.room_work;
        observed.picture = played.picture;
        observed.sound = played.sound;
        observed.cue = played.cue;
    } else {
        expected.sound = None;
        expected.cue = None;
    }
    found.extend(mismatches(&expected, &observed));
    found
}

fn implied_baby_phase(observed: &Fields) -> Option<String> {
    let phase = if observed.cry.is_some() || observed.vx.is_some() {
        "following"
    } else if observed.drops_shed.is_some() || observed.vy.is_some() {
        "rising"
    } else if observed.x.is_some() || observed.y.is_some() || observed.baby_age.is_some() {
        "inside"
    } else {
        return None;
    };
    Some(phase.to_owned())
}

fn load() -> (VectorFile, Encounter, Names) {
    let file: VectorFile =
        toml::from_str(&vector_file::read("screens-discovery").unwrap()).unwrap();
    let mut names = Names::default();
    let encounter = Encounter::new(scene(&file.scene, &mut names));
    (file, encounter, names)
}

#[test]
fn every_vector_passes() {
    let (file, encounter, names) = load();
    let mut failures = Vec::new();
    for vector in &file.vector {
        let found = match vector.source {
            Source::Constructed => run_constructed(vector, &encounter, &names),
            Source::Recorded => run_recorded(vector, &encounter, &names, &file),
        };
        failures.extend(
            found
                .into_iter()
                .map(|line| format!("{}: {line}", vector.id)),
        );
    }
    assert!(
        failures.is_empty(),
        "failing vectors:\n{}",
        failures.join("\n")
    );
}

#[test]
fn an_unfinished_finish_request_does_not_carry_into_the_next_cut() {
    let (file, encounter, _) = load();
    let vector = file
        .vector
        .iter()
        .find(|row| row.id == "C-unfinished-finish")
        .unwrap();
    let mut state = restore(&vector.before, &encounter.scene);
    let before = state.clone();
    let (centre, request, cut) = inputs(&vector.inputs);
    let mut room = SampleRoom {
        centre,
        work: Vec::new(),
    };

    assert_eq!(
        encounter
            .step(&mut state, &mut room, Cut { request, end: cut })
            .unwrap(),
        quiet()
    );
    assert_eq!(state, before);
    assert_eq!(room.work, []);

    let resumed = encounter
        .step(
            &mut state,
            &mut room,
            Cut {
                request: None,
                end: CutEnd::Finished,
            },
        )
        .unwrap();
    assert_eq!(state.egg, Egg::Spent);
    assert_eq!(resumed.sounds, [encounter.scene.cry_sound]);
    assert_eq!(resumed.reply, DiscoveryReply::Playing);
    assert!(matches!(resumed.picture, Publication::Visible { .. }));
    assert_eq!(room.work, [RoomWork::Turn, RoomWork::Figures]);

    room.work.clear();
    let finished = encounter
        .step(
            &mut state,
            &mut room,
            Cut {
                request: Some(DiscoveryRequest::FinishDiscovery),
                end: CutEnd::Finished,
            },
        )
        .unwrap();
    assert_eq!(finished.picture, Publication::Empty);
    assert_eq!(state, DiscoveryState::dormant());
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn failed_finished_start_preserves_the_incoming_snapshot() {
    let (_, encounter, _) = load();
    let before = DiscoveryState::dormant();
    let mut state = before.clone();
    let mut room = FailingRoom::default();

    let result = encounter.step(
        &mut state,
        &mut room,
        Cut {
            request: Some(DiscoveryRequest::StartDiscovery),
            end: CutEnd::Finished,
        },
    );
    assert_eq!(result, Err(RoomFailure("room turn failed")));
    assert_eq!(state, before);
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn failed_last_room_turn_keeps_the_encounter_visible() {
    let (file, encounter, _) = load();
    let vector = file.vector.iter().find(|row| row.id == "C-hide").unwrap();
    let before = restore(&vector.before, &encounter.scene);
    let mut state = before.clone();
    let mut room = FailingRoom::default();

    let result = encounter.step(
        &mut state,
        &mut room,
        Cut {
            request: Some(DiscoveryRequest::FinishDiscovery),
            end: CutEnd::Finished,
        },
    );
    assert_eq!(result, Err(RoomFailure("room turn failed")));
    assert_eq!(state, before);
    assert!(Encounter::room_turn_pending(&state));
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn interrupted_room_query_reads_carried_visibility() {
    let (_, encounter, _) = load();
    let mut state = DiscoveryState::dormant();
    let mut room = SampleRoom {
        centre: ROOM_FIGURE.anchor,
        work: Vec::new(),
    };
    assert!(!Encounter::room_turn_pending(&state));

    let placed = encounter
        .step(
            &mut state,
            &mut room,
            Cut {
                request: Some(DiscoveryRequest::StartDiscovery),
                end: CutEnd::Unfinished,
            },
        )
        .unwrap();
    assert_eq!(placed, quiet());
    assert!(Encounter::room_turn_pending(&state));
    assert_eq!(room.work, []);

    let finished = encounter
        .step(
            &mut state,
            &mut room,
            Cut {
                request: Some(DiscoveryRequest::FinishDiscovery),
                end: CutEnd::Finished,
            },
        )
        .unwrap();
    assert_eq!(finished.picture, Publication::Empty);
    assert!(!Encounter::room_turn_pending(&state));
    assert_eq!(room.work, [RoomWork::Turn]);
}

#[test]
fn a_restored_pulse_age_stays_within_the_cycle() {
    let (file, encounter, names) = load();
    let cycle = &encounter.scene.baby;
    let length = file.scene.baby.iter().map(|(_, hold)| *hold).sum::<u16>();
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
    let (file, ..) = load();
    for vector in &file.vector {
        assert!(!vector.entries.is_empty(), "{} names no entry", vector.id);
    }
}

#[test]
fn every_entry_a_vector_names_has_a_constructed_one() {
    let (file, ..) = load();
    for name in file.vector.iter().flat_map(|vector| &vector.entries) {
        let constructed = file
            .vector
            .iter()
            .any(|vector| vector.source == Source::Constructed && vector.entries.contains(name));
        assert!(constructed, "{name} has no constructed vector");
    }
}
