#![cfg(test)]

mod body_vectors;
mod boost_effect_vectors;
mod cannon_vectors;
mod colour_vectors;
mod dust_vectors;
mod elevator_vectors;
mod flicker_vectors;
mod hurt_vectors;
mod program_look_vectors;
mod reach_vectors;
mod touchdown_vectors;

use core::num::Wrapping;
use std::collections::BTreeMap;

use enum_map::EnumMap;
use player::appearance::{
    Activity, Ahead, Animation, Appearance, AppearanceContent, AppearanceFrame, AppearanceProgram,
    AppearanceRefusal, AppearanceRules, BoostStage, Branch, CannonDelay, Charge,
    ChargeGlowPosition, Clip, ClipMarks, ClipProgress, ClipSlowdown, ColourSequences, Control,
    Dash, Figure, FrameOutputs, FramePart, Frames, Hold, HurtCount, Inputs, Laps, LapsLeft, Liquid,
    MissingClip, MountedFrame, MoveEvent, Pace, Paces, PaletteOpportunity, PulseColours, Reading,
    ShownFrames, Step, VisorDelay, VisorStep, update,
};
use player::pose::{Action, ClipEnd, Gun, Legs, Sprite};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde::de::value::{Error, StrDeserializer};
use sound::{CueId, EffectOccasion, SoundsWaiting};
use types::program::{self, Program};
use types::suit::Suit;
use types::{Fixed, Item, Set, WholeEnergy};
use types::{fixed, set_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum Presence {
    #[default]
    Absent,
    Present,
}

types::stored_choice!(Presence, false => Absent, true => Present);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum ActivityState {
    #[default]
    Inactive,
    Active,
}

types::stored_choice!(ActivityState, false => Inactive, true => Active);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Drawn {
    Hidden,
    Visible,
}

types::stored_choice!(Drawn, false => Hidden, true => Visible);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum SpriteFlip {
    Normal,
    Mirrored,
}

types::stored_choice!(SpriteFlip, false => Normal, true => Mirrored);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum Preservation {
    #[default]
    AllowChange,
    Preserve,
}

types::stored_choice!(Preservation, false => AllowChange, true => Preserve);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum CannonReadiness {
    Waiting,
    Ready,
}

types::stored_choice!(CannonReadiness, false => Waiting, true => Ready);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum CheckpointRestore {
    #[default]
    Keep,
    Restore,
}

types::stored_choice!(CheckpointRestore, false => Keep, true => Restore);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum BodyLookup {
    #[default]
    Found,
    Missing,
}

types::stored_choice!(BodyLookup, false => Found, true => Missing);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum Submission {
    Skipped,
    Submitted,
}

types::stored_choice!(Submission, false => Skipped, true => Submitted);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum DrawingPass {
    #[default]
    Continues,
    Suspended,
}

types::stored_choice!(DrawingPass, false => Continues, true => Suspended);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Default)]
#[serde(from = "bool")]
enum Preparation {
    #[default]
    Waiting,
    Prepared,
}

types::stored_choice!(Preparation, false => Waiting, true => Prepared);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(from = "bool")]
enum EnergyChange {
    Kept,
    Fell,
}

types::stored_choice!(EnergyChange, false => Kept, true => Fell);

#[expect(
    clippy::print_stdout,
    reason = "report how many vectors each appearance test executed"
)]
fn report(message: std::fmt::Arguments<'_>) {
    println!("{message}");
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    #[serde(rename = "append")]
    _ordinary_appends: serde::de::IgnoredAny,
    initialization: Initialization,
    paces: PacesTable,
    clips: BTreeMap<String, ClipTable>,
    vector: Vec<Vector>,
    opportunity: Vec<OpportunityVector>,
    appearance_work: Vec<AppearanceWork>,
    cannon_readiness: Vec<cannon_vectors::CannonHistory>,
    ordinary_dry_colours: colour_vectors::ColourVectors,
    hurt_colours: Vec<hurt_vectors::HurtVector>,
    drawn_energy: Vec<hurt_vectors::DrawnEnergyVector>,
    elevator_body: Vec<elevator_vectors::ElevatorVector>,
    protection_flicker: Vec<flicker_vectors::FlickerVector>,
    wall_jump_dust: Vec<dust_vectors::DustVector>,
    body_picture: Vec<body_vectors::BodyPictureVector>,
    push_at_draw: Vec<body_vectors::PushVector>,
    passage_body: Vec<body_vectors::PassageVector>,
    recoil_restart: Vec<reach_vectors::RecoilVector>,
    elevator_reach: Vec<reach_vectors::ReachVector>,
    dash_from_moves: Vec<reach_vectors::DashVector>,
    dust_arrival: Vec<touchdown_vectors::ArrivalVector>,
    touchdown_atmosphere: Vec<touchdown_vectors::AtmosphereVector>,
    intro_placement: Vec<reach_vectors::PlacementVector>,
    program_look: Vec<program_look_vectors::ProgramLookVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Initialization {
    step: u8,
    left: u8,
    stage: u8,
    laps: u8,
    kept: String,
    cannon_delay: u8,
    visor_delay: u8,
    visor_step: u8,
    charge_glow_position: u8,
    hurt_count: u8,
    dust: DustAtInitialization,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum DustAtInitialization {
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PacesTable {
    plain: Vec<u8>,
    boosted: [Vec<u8>; 5],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClipTable {
    steps: Vec<String>,
    kick: Option<u8>,
    fast_fall: Option<u8>,
    rising: Option<u8>,
    #[serde(default)]
    contacts: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    #[serde(default)]
    rules: RulesTable,
    before: Before,
    #[serde(default)]
    ahead: AheadTable,
    inputs: VectorInputs,
    after: After,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct RulesTable {
    breathing_threshold: Option<u16>,
    restart_frames: Option<u8>,
    fast_fall_speed: Option<String>,
    fast_fall_frames: Option<u8>,
    rising_frames: Option<u8>,
    laps_per_stage: Option<[u8; 5]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
struct AheadTable {
    end: String,
    turned_far: player::appearance::SpinTurn,
}

impl Default for AheadTable {
    fn default() -> Self {
        Self {
            end: "None".to_owned(),
            turned_far: player::appearance::SpinTurn::NotFarEnough,
        }
    }
}

const DEFAULT_KEPT: &str = "Still";

#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Before {
    step: u8,
    left: u8,
    stage: u8,
    laps: u8,
    kept: String,
    cannon_delay: Option<u8>,
    visor_delay: Option<u8>,
    visor_step: Option<u8>,
    charge_glow_position: Option<u8>,
}

impl Default for Before {
    fn default() -> Self {
        Self {
            step: 0,
            left: 0,
            stage: 0,
            laps: 0,
            kept: DEFAULT_KEPT.to_owned(),
            cannon_delay: None,
            visor_delay: None,
            visor_step: None,
            charge_glow_position: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    step: u8,
    left: u8,
    stage: u8,
    laps: u8,
    kept: Option<String>,
    cannon_delay: Option<u8>,
    visor_delay: Option<u8>,
    visor_step: Option<u8>,
    charge_glow_position: Option<u8>,
    #[serde(default)]
    sounds: Vec<String>,
}

struct NamedMemory {
    cannon_delay: Option<u8>,
    visor_delay: Option<u8>,
    visor_step: Option<u8>,
    charge_glow_position: Option<u8>,
}

impl NamedMemory {
    fn over(self, base: Appearance) -> Appearance {
        let mut state = base;
        if let Some(frames) = self.cannon_delay {
            state.cannon = cannon_delay(frames);
        }
        if let Some(delay) = self.visor_delay {
            state.colours.visor_delay = VisorDelay::new(delay);
        }
        if let Some(step) = self.visor_step {
            state.colours.visor_step = VisorStep::new(step);
        }
        if let Some(position) = self.charge_glow_position {
            state.colours.charge_glow_position = ChargeGlowPosition::new(position);
        }
        state
    }
}

fn cannon_delay(frames: u8) -> CannonDelay {
    let Some(delay) = CannonDelay::new(frames) else {
        panic!("expected a cannon delay of 0 to 2 frames, found {frames}");
    };
    delay
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
struct VectorInputs {
    pose: String,
    clip: Option<String>,
    pose_after: Option<String>,
    clip_after: Option<String>,
    energy: u16,
    items: Vec<String>,
    dash: String,
    submerged: player::appearance::Submersion,
    run_held: player::appearance::ButtonHold,
    handed_over: player::movement::AnimationHandover,
    standing_restarts: Presence,
    wall_jump_readied: Presence,
    heading_down: player::appearance::DrawVerticalHeading,
    step_slowdown: u8,
    start_slowdown: u8,
    vertical_speed: String,
    sounds_waiting: u8,
    cinematic: player::movement::MovementCinematic,
    boss: ActivityState,
    special_colours: player::appearance::TimedSpecialColour,
    shoot_held: player::appearance::ButtonHold,
    charge: u16,
    prepared: Preparation,
}

const DEFAULT_ENERGY: u16 = 99;
const DEFAULT_DASH: &str = "Off";
const DEFAULT_VERTICAL_SPEED: &str = "+0000.0000";

impl Default for VectorInputs {
    fn default() -> Self {
        Self {
            pose: String::new(),
            clip: None,
            pose_after: None,
            clip_after: None,
            energy: DEFAULT_ENERGY,
            items: Vec::new(),
            dash: DEFAULT_DASH.to_owned(),
            submerged: player::appearance::Submersion::AboveLiquid,
            run_held: player::appearance::ButtonHold::Released,
            handed_over: player::movement::AnimationHandover::NoHandover,
            standing_restarts: Presence::Absent,
            wall_jump_readied: Presence::Absent,
            heading_down: player::appearance::DrawVerticalHeading::UpOrStill,
            step_slowdown: 0,
            start_slowdown: 0,
            vertical_speed: DEFAULT_VERTICAL_SPEED.to_owned(),
            sounds_waiting: 0,
            cinematic: player::movement::MovementCinematic::Inactive,
            boss: ActivityState::Inactive,
            special_colours: player::appearance::TimedSpecialColour::Inactive,
            shoot_held: player::appearance::ButtonHold::Released,
            charge: 0,
            prepared: Preparation::Waiting,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpportunityVector {
    id: String,
    source: String,
    kind: OpportunityKind,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    after: After,
    inputs: VectorInputs,
    expected: ExpectedOpportunity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OpportunityKind {
    Contact,
    PoseSelected,
    NormalDraw,
    PassageEntry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedOpportunity {
    sounds: Vec<String>,
    contact: Presence,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PartName {
    Initialization,
    Movement,
    Preparation,
    Drawing,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AppearanceWork {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    parts: Vec<PartName>,
    before: Before,
    inputs: VectorInputs,
    sounds: Vec<String>,
    contact: Presence,
    after: After,
}

fn named<T: DeserializeOwned>(name: &str) -> T {
    let Ok(member) = T::deserialize(StrDeserializer::<Error>::new(name)) else {
        panic!("expected the name of a member, found {name:?}");
    };
    member
}

const UNAVAILABLE: &str = "Unavailable";

fn reading<T: DeserializeOwned>(name: &str) -> Reading<T> {
    if name == UNAVAILABLE {
        Reading::Unreadable
    } else {
        Reading::Read(named(name))
    }
}

fn suit_reading(name: Option<&str>) -> Reading<Suit> {
    match name {
        Some(UNAVAILABLE) => Reading::Unreadable,
        Some(name) => Reading::Read(named(name)),
        None => Reading::Read(Suit::Power),
    }
}

fn action(name: &str) -> Action {
    let Some((variant, held)) = name.strip_suffix(')').and_then(|rest| rest.split_once('(')) else {
        return named(name);
    };
    match variant {
        "Landing" => Action::Landing(named(held)),
        "Turning" => Action::Turning(named(held)),
        _ => panic!("expected an action with a payload, found {name:?}"),
    }
}

fn figure(text: &str) -> Figure {
    let words: Vec<&str> = text.split_whitespace().collect();
    let [body, action_name, facing, aim, rest @ ..] = words.as_slice() else {
        panic!("expected a pose \"BODY ACTION FACING AIM\", found {text:?}");
    };
    let mut figure = Figure {
        pose: player::pose::Pose {
            body: named(body),
            action: action(action_name),
            facing: named(facing),
            aim: named(aim),
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: Sprite::Plain,
    };
    for word in rest {
        match *word {
            "Drawn" => figure.pose.gun = Gun::Drawn,
            "Striding" => figure.pose.legs = Legs::Striding,
            sprite => figure.sprite = named(sprite),
        }
    }
    figure
}

fn step_number(text: &str) -> Step {
    let Ok(step) = text.parse() else {
        panic!("expected a step number, found {text:?}");
    };
    Step(step)
}

fn instruction(cell: &str) -> program::Step<AppearanceProgram> {
    let words: Vec<&str> = cell.split_whitespace().collect();
    match words.as_slice() {
        ["rest"] => program::Step::Family(Control::Rest),
        ["breathe"] => program::Step::Family(Control::Breathe),
        ["end"] => program::Step::Family(Control::End),
        ["end-unless-jump"] => program::Step::Family(Control::EndUnlessJump),
        ["again", to] => program::Step::Family(Control::Again(step_number(to))),
        ["branch", spin, space_jump, screw_attack] => {
            program::Step::Family(Control::Branch(Branch {
                spin: step_number(spin),
                space_jump: step_number(space_jump),
                screw_attack: step_number(screw_attack),
            }))
        }
        [frames] => {
            let Ok(frames) = frames.parse() else {
                panic!("expected a step's cell, found {cell:?}");
            };
            AppearanceProgram::show(hold(frames), None)
        }
        _ => panic!("expected a step's cell, found {cell:?}"),
    }
}

fn hold(frames: u8) -> Hold {
    let Some(hold) = Hold::new(frames) else {
        panic!("expected a hold of 1 to 127 frames, found {frames}");
    };
    hold
}

fn shown(frames: u8) -> ShownFrames {
    let Some(shown) = ShownFrames::new(frames) else {
        panic!("expected 1 to 126 frames shown, found {frames}");
    };
    shown
}

fn slowdown(frames: u8) -> ClipSlowdown {
    let Some(slowdown) = ClipSlowdown::new(frames) else {
        panic!("expected a slowdown of 0 to 3 frames, found {frames}");
    };
    slowdown
}

const PART_DIGITS: usize = 4;
const HEX: u32 = 16;

fn speed_size(text: &str) -> Fixed {
    let part = |digits: &str| {
        assert_eq!(
            digits.len(),
            PART_DIGITS,
            "expected a speed \"PPPP.SSSS\", found {text:?}"
        );
        let Ok(part) = u16::from_str_radix(digits, HEX) else {
            panic!("expected a speed \"PPPP.SSSS\", found {text:?}");
        };
        part
    };
    let Some((pixel, sub)) = text.split_once('.') else {
        panic!("expected a speed \"PPPP.SSSS\", found {text:?}");
    };
    fixed(Wrapping(part(pixel)), part(sub))
}

fn vertical_speed(text: &str) -> Fixed {
    let expected = format!("expected a vertical speed \"+PPPP.SSSS\", found {text:?}");
    let (sign, size) = text.split_at_checked(1).expect(&expected);
    match sign {
        "+" => speed_size(size),
        "-" => -speed_size(size),
        _ => panic!("{expected}"),
    }
}

fn rules(given: &RulesTable) -> AppearanceRules {
    let game = AppearanceRules::VANILLA;
    let mut rules = AppearanceRules {
        breathing_threshold: given
            .breathing_threshold
            .unwrap_or(game.breathing_threshold),
        ..game
    };
    if let Some(frames) = given.restart_frames {
        rules.restart_frames = shown(frames);
    }
    if let Some(speed) = given.fast_fall_speed.as_deref() {
        rules.fast_fall_speed = speed_size(speed);
    }
    if let Some(frames) = given.fast_fall_frames {
        rules.fast_fall_frames = shown(frames);
    }
    if let Some(frames) = given.rising_frames {
        rules.rising_frames = shown(frames);
    }
    if let Some(laps) = given.laps_per_stage {
        rules.laps_per_stage = EnumMap::from_array(laps.map(stage_laps));
    }
    rules
}

fn stage_laps(count: u8) -> Laps {
    let Some(laps) = Laps::new(count) else {
        panic!("expected a stage of 1 lap or more, found {count}");
    };
    laps
}

fn clip(table: &ClipTable, frames: impl IntoIterator<Item = (Step, MountedFrame)>) -> Clip {
    let program = Program(table.steps.iter().map(|cell| instruction(cell)).collect());
    let marks = ClipMarks {
        kick: table.kick.map(Step),
        fast_fall: table.fast_fall.map(Step),
        rising: table.rising.map(Step),
        contacts: table.contacts.iter().copied().map(Step).collect(),
    };
    let mut clip = Clip::new(program, marks);
    for (step, frame) in frames {
        assert_eq!(
            clip.mount_frame(step, frame),
            Ok(()),
            "expected a clip row at {step:?}"
        );
    }
    clip
}

fn pace(holds: &[u8]) -> Pace {
    Pace(holds.iter().copied().map(hold).collect())
}

fn animation(step: u8, left: u8, stage: u8, laps: u8) -> Animation {
    let without_booster = Animation {
        progress: ClipProgress::new(Step(step), Frames(left)),
        stage: BoostStage::ALL[usize::from(stage)],
        laps_left: LapsLeft::WithoutBooster,
    };
    let Some(laps) = Laps::new(laps) else {
        return without_booster;
    };
    Animation {
        laps_left: LapsLeft::WithBooster(laps),
        ..without_booster
    }
}

fn untouched_cannon() -> CannonDelay {
    CannonDelay::new(1).expect("expected a delay of 1 to be in range")
}

const UNTOUCHED_COLOURS: ColourSequences = ColourSequences {
    visor_delay: VisorDelay::new(19),
    visor_step: VisorStep::new(2),
    charge_glow_position: ChargeGlowPosition::new(4),
};

fn whole_energy(count: u16) -> WholeEnergy {
    let Some(energy) = WholeEnergy::new(count) else {
        panic!("expected an energy of 0 to 32767, found {count}");
    };
    energy
}

fn initialized() -> Appearance {
    Appearance::initialized(whole_energy(DEFAULT_ENERGY))
}

fn untouched() -> Appearance {
    Appearance {
        cannon: untouched_cannon(),
        colours: UNTOUCHED_COLOURS,
        ..initialized()
    }
}

fn before_state(given: &Before, unnamed: Appearance) -> Appearance {
    let memory = NamedMemory {
        cannon_delay: given.cannon_delay,
        visor_delay: given.visor_delay,
        visor_step: given.visor_step,
        charge_glow_position: given.charge_glow_position,
    };
    memory.over(Appearance {
        animation: animation(given.step, given.left, given.stage, given.laps),
        kept_action: action(&given.kept),
        ..unnamed
    })
}

fn after_state(given: &After, before: Appearance) -> Appearance {
    let memory = NamedMemory {
        cannon_delay: given.cannon_delay,
        visor_delay: given.visor_delay,
        visor_step: given.visor_step,
        charge_glow_position: given.charge_glow_position,
    };
    let mut state = Appearance {
        animation: animation(given.step, given.left, given.stage, given.laps),
        ..before
    };
    if let Some(kept) = given.kept.as_deref() {
        state.kept_action = action(kept);
    }
    memory.over(state)
}

fn frame(given: &VectorInputs, mut parts: Set<FramePart>) -> AppearanceFrame {
    parts[FramePart::Preparation] |= bool::from(given.prepared);
    AppearanceFrame {
        inputs: inputs(given),
        parts,
        item_controls: types::item_controls::ItemControlOutcome::Skipped,
        palette: PaletteOpportunity::Absent,
    }
}

fn kept(state: Appearance) -> Appearance {
    let text = toml::to_string(&state).expect("expected the appearance State to save");
    let restored: Appearance =
        toml::from_str(&text).expect("expected the saved appearance State to restore");
    assert_eq!(
        toml::to_string(&restored).expect("expected the restored State to save"),
        text,
        "expected the State restored as saved"
    );
    restored
}

fn play_observing(
    state: Appearance,
    (frame, waiting): (&AppearanceFrame, SoundsWaiting),
    content: &impl AppearanceContent,
    rules: &AppearanceRules,
) -> (Appearance, FrameOutputs) {
    let (after, outputs) = match update(
        kept(state),
        (frame, player::appearance::BoostSound::Observed(waiting)),
        content,
        rules,
    ) {
        Ok(played) => played,
        Err(refused) => panic!("appearance refused {refused:?}"),
    };
    (kept(after), outputs)
}

fn play(
    state: Appearance,
    frame: &AppearanceFrame,
    content: &impl AppearanceContent,
    rules: &AppearanceRules,
) -> (Appearance, FrameOutputs) {
    play_observing(state, (frame, SoundsWaiting::NONE), content, rules)
}

struct VectorContent<'a> {
    clips: Vec<(Figure, &'a Clip)>,
    library: &'a Library,
}

impl AppearanceContent for VectorContent<'_> {
    fn clip(&self, figure: &Figure) -> Option<&Clip> {
        self.clips
            .iter()
            .find(|(given, _)| given == figure)
            .map(|&(_, clip)| clip)
    }

    fn paces(&self) -> &Paces {
        &self.library.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.library.pulse_colours
    }
}

struct Library {
    clips: BTreeMap<String, Clip>,
    paces: Paces,
    pulse_colours: PulseColours,
}

impl Library {
    fn clip(&self, name: &str) -> &Clip {
        let Some(clip) = self.clips.get(name) else {
            panic!("expected a clip named {name}");
        };
        clip
    }

    const fn without_clips(&self) -> VectorContent<'_> {
        VectorContent {
            clips: Vec::new(),
            library: self,
        }
    }
}

fn read_file() -> (VectorFile, Library) {
    let file: VectorFile = vector_file::load("samus-appearance").expect("the vector file reads");
    let clips = file
        .clips
        .iter()
        .map(|(name, table)| (name.clone(), clip(table, [])))
        .collect();
    let paces = Paces {
        plain: pace(&file.paces.plain),
        boosted: EnumMap::from_array(file.paces.boosted.each_ref().map(|holds| pace(holds))),
    };
    let library = Library {
        clips,
        paces,
        pulse_colours: hurt_vectors::invented_pulse_colours(),
    };
    (file, library)
}

const PARAMETERS: [&str; 5] = [
    "Breathing",
    "StandingRestart",
    "FastFall",
    "RisingHold",
    "BoostStages",
];

fn inputs(given: &VectorInputs) -> Inputs {
    let start = figure(&given.pose);
    let mut moves = Set::<MoveEvent>::default();
    moves[MoveEvent::StandingRestart] = given.standing_restarts.into();
    moves[MoveEvent::WallJumpReadied] = given.wall_jump_readied.into();
    moves[MoveEvent::HandedOver] = given.handed_over.into();
    let mut items = Set::<Item>::default();
    for item in &given.items {
        items[named::<Item>(item)] = true;
    }
    let mut activities = Set::<Activity>::default();
    activities[Activity::Cinematic] = given.cinematic.into();
    activities[Activity::Boss] = given.boss.into();
    activities[Activity::SpecialColourTime] = given.special_colours.into();
    let pose_after = given.pose_after.as_deref().map(figure);
    Inputs {
        figure: start,
        figure_after: pose_after.unwrap_or(start),
        moves,
        dash: named::<Dash>(&given.dash),
        run_held: given.run_held,
        heading_down: given.heading_down,
        vertical_speed: vertical_speed(&given.vertical_speed),
        energy: whole_energy(given.energy),
        items: items.into(),
        liquid: Liquid {
            step_slowdown: slowdown(given.step_slowdown),
            start_slowdown: slowdown(given.start_slowdown),
            submerged: given.submerged,
        },
        activities,
        shoot_held: given.shoot_held,
        charge: charge(given.charge),
    }
}

fn sounds_waiting(count: u8) -> SoundsWaiting {
    let Some(waiting) = SoundsWaiting::new(count) else {
        panic!("expected 0 to 15 sounds waiting, found {count}");
    };
    waiting
}

fn charge(frames: u16) -> Charge {
    let Some(charge) = Charge::new(frames) else {
        panic!("expected a charge of 0 to 32767 frames, found {frames}");
    };
    charge
}

fn moving_content<'a>(id: &str, given: &VectorInputs, library: &'a Library) -> VectorContent<'a> {
    let inputs = inputs(given);
    assert!(
        inputs.figure != inputs.figure_after || given.clip_after.is_none(),
        "{id}: expected one clip for one figure"
    );
    let clip_after = given.clip_after.as_deref().or(given.clip.as_deref());
    let clips = [
        (inputs.figure, given.clip.as_deref()),
        (inputs.figure_after, clip_after),
    ]
    .into_iter()
    .filter_map(|(figure, name)| Some((figure, library.clip(name?))))
    .collect();
    VectorContent { clips, library }
}

fn end(name: &str) -> Option<ClipEnd> {
    match name {
        "None" => None,
        other => Some(named(other)),
    }
}

fn sounds(names: &[String]) -> Vec<CueId> {
    names.iter().map(|name| named(name)).collect()
}

fn asked(outputs: &FrameOutputs) -> Vec<CueId> {
    outputs
        .offers()
        .map(|offer| {
            assert_eq!(offer.occasion, EffectOccasion::Usual, "{:?}", offer.cue);
            offer.cue
        })
        .collect()
}

fn run(vector: &Vector, library: &Library) -> Result<(), String> {
    let given = &vector.inputs;
    assert!(
        given.prepared == Preparation::Waiting,
        "{}: expected a vector to have her moves alone",
        vector.id
    );
    let content = moving_content(&vector.id, given, library);
    let before = before_state(&vector.before, untouched());
    let frame = frame(given, set_of([FramePart::Movement]));
    let ahead = Ahead {
        end: end(&vector.ahead.end),
        spin_turn: vector.ahead.turned_far,
    };
    assert_eq!(
        Ahead::of(&kept(before), frame.inputs.figure, &content),
        Ok(ahead),
        "{}: expected the read-ahead samus-movement asks before its step",
        vector.id
    );
    let (after, outputs) = play_observing(
        before,
        (&frame, sounds_waiting(given.sounds_waiting)),
        &content,
        &rules(&vector.rules),
    );
    let expected = (
        after_state(&vector.after, before),
        sounds(&vector.after.sounds),
        None,
        None,
        before.cannon.may_follow(),
    );
    let actual = (
        after,
        asked(&outputs),
        outputs.contact,
        outputs.dry_colours,
        after.cannon.may_follow(),
    );
    if expected == actual {
        return Ok(());
    }
    Err(format!(
        "{} ({}):\n  expected {expected:?}\n  actual   {actual:?}",
        vector.id, vector.source
    ))
}

#[test]
fn every_vector_passes() {
    let (file, library) = read_file();
    let count = vector_file::check_cases(file.vector.iter().map(|vector| run(vector, &library)));
    report(format_args!("{count} animation vectors passed"));
}

#[test]
fn every_adjusted_vector_exercises_parameters() {
    let (file, _) = read_file();
    let fixed: Vec<String> = file
        .vector
        .iter()
        .filter(|vector| rules(&vector.rules) != AppearanceRules::VANILLA)
        .flat_map(|vector| {
            vector
                .entries
                .iter()
                .filter(|entry| !PARAMETERS.contains(&entry.as_str()))
                .map(|entry| format!("{}: {entry}", vector.id))
        })
        .collect();
    assert!(
        fixed.is_empty(),
        "expected adjusted vectors to exercise parameters alone, found {fixed:?}"
    );
}

#[test]
fn a_figure_with_no_clip_is_given_back() {
    let (_, library) = read_file();
    let given = VectorInputs {
        pose: "Upright Still Right Forward".to_owned(),
        pose_after: Some("Upright TakingOff Right Forward".to_owned()),
        ..VectorInputs::default()
    };
    let frame = frame(&given, set_of([FramePart::Movement]));
    let none = library.without_clips();
    let state = initialized();
    assert_eq!(
        update(
            state,
            (
                &frame,
                player::appearance::BoostSound::Observed(SoundsWaiting::NONE)
            ),
            &none,
            &AppearanceRules::VANILLA
        ),
        Err(AppearanceRefusal::Clip(MissingClip(frame.inputs.figure))),
        "expected the starting figure missing"
    );
    assert_eq!(
        Ahead::of(&state, frame.inputs.figure, &none),
        Err(MissingClip(frame.inputs.figure)),
        "expected the read-ahead's figure missing"
    );
    let only_start = VectorContent {
        clips: Vec::from([(frame.inputs.figure, library.clip("stand"))]),
        library: &library,
    };
    assert_eq!(
        update(
            state,
            (
                &frame,
                player::appearance::BoostSound::Observed(SoundsWaiting::NONE)
            ),
            &only_start,
            &AppearanceRules::VANILLA
        ),
        Err(AppearanceRefusal::Clip(MissingClip(
            frame.inputs.figure_after
        ))),
        "expected the figure she takes missing"
    );
}

fn part_of(kind: OpportunityKind) -> FramePart {
    match kind {
        OpportunityKind::Contact | OpportunityKind::PoseSelected => FramePart::Movement,
        OpportunityKind::NormalDraw => FramePart::Drawing,
        OpportunityKind::PassageEntry => FramePart::PassageEntry,
    }
}

fn check_contact(outputs: &FrameOutputs, frame: &AppearanceFrame, at_start: Animation, id: &str) {
    let Some(contact) = outputs.contact else {
        return;
    };
    assert_eq!(
        contact.figure.pose.action,
        Action::Running,
        "{id}: expected the contact of a run"
    );
    assert_eq!(
        contact.figure, frame.inputs.figure,
        "{id}: expected the contact's figure to be hers as the frame starts"
    );
    assert_eq!(
        contact.progress, at_start.progress,
        "{id}: expected the contact's progress to be hers as the frame starts"
    );
}

fn run_opportunity(vector: &OpportunityVector, library: &Library) {
    let id = &vector.id;
    let given = &vector.inputs;
    let part = part_of(vector.kind);
    let before = before_state(&vector.before, untouched());
    let frame = frame(given, set_of([part]));
    let content = moving_content(id, given, library);
    let (after, outputs) = play_observing(
        before,
        (&frame, sounds_waiting(given.sounds_waiting)),
        &content,
        &AppearanceRules::VANILLA,
    );
    assert_eq!(
        after,
        after_state(&vector.after, before),
        "{id} ({}): expected her whole State as `after` gives it",
        vector.source
    );
    assert_eq!(
        outputs.contact.is_some(),
        bool::from(vector.expected.contact),
        "{id}: expected the graphical contact as `expected` gives it"
    );
    assert_eq!(
        asked(&outputs),
        sounds(&vector.expected.sounds),
        "{id}: expected the sounds as `expected` gives them, in order"
    );
    check_contact(&outputs, &frame, before.animation, id);
}

#[test]
fn every_sound_opportunity_passes() {
    let (file, library) = read_file();
    let count = vector_file::for_each_case(&file.opportunity, |vector| {
        assert!(
            vector.after.sounds.is_empty(),
            "{}: expected the sounds under `expected`",
            vector.id
        );
        run_opportunity(vector, &library);
    });
    report(format_args!("{count} sound-opportunity vectors passed"));
}

const fn frame_part(name: PartName) -> FramePart {
    match name {
        PartName::Initialization => FramePart::Initialization,
        PartName::Movement => FramePart::Movement,
        PartName::Preparation => FramePart::Preparation,
        PartName::Drawing => FramePart::Drawing,
    }
}

fn frame_parts(names: &[PartName], id: &str) -> Set<FramePart> {
    let mut parts = Set::<FramePart>::default();
    for &name in names {
        let part = frame_part(name);
        assert!(!parts[part], "{id}: expected {part:?} once");
        parts[part] = true;
    }
    parts
}

fn work_frame(work: &AppearanceWork) -> AppearanceFrame {
    frame(&work.inputs, frame_parts(&work.parts, &work.id))
}

fn run_work(work: &AppearanceWork, library: &Library) {
    let id = &work.id;
    let frame = work_frame(work);
    let content = moving_content(id, &work.inputs, library);
    let unnamed = Appearance::initialized(whole_energy(work.inputs.energy));
    let before = before_state(&work.before, unnamed);
    let (after, outputs) = play_observing(
        before,
        (&frame, sounds_waiting(work.inputs.sounds_waiting)),
        &content,
        &AppearanceRules::VANILLA,
    );
    assert!(
        work.after.sounds.is_empty(),
        "{id}: expected the sounds at the case's top level"
    );
    assert_eq!(
        after,
        after_state(&work.after, before),
        "{id} ({}): expected her State as `after` gives it, from one animation update at most",
        work.source
    );
    assert_eq!(
        asked(&outputs),
        sounds(&work.sounds),
        "{id}: expected every request `sounds` gives, in order"
    );
    assert_eq!(
        outputs.contact.is_some(),
        bool::from(work.contact),
        "{id}: expected the graphical contact `contact` gives"
    );
    check_contact(&outputs, &frame, before.animation, id);
}

#[test]
fn her_state_at_initialization_is_the_files() {
    let (file, _) = read_file();
    let given = &file.initialization;
    let DustAtInitialization::None = given.dust;
    for energy in [
        WholeEnergy::ZERO,
        whole_energy(DEFAULT_ENERGY),
        WholeEnergy::MAX,
    ] {
        let expected = Appearance {
            animation: animation(given.step, given.left, given.stage, given.laps),
            kept_action: action(&given.kept),
            cannon: CannonDelay::new(given.cannon_delay)
                .expect("expected a cannon delay of 0 to 2 frames"),
            colours: ColourSequences {
                visor_delay: VisorDelay::new(given.visor_delay),
                visor_step: VisorStep::new(given.visor_step),
                charge_glow_position: ChargeGlowPosition::new(given.charge_glow_position),
            },
            hurt_count: HurtCount::new(given.hurt_count).expect("expected a hurt count of 0 to 59"),
            drawn_energy: energy,
            dust: None,
        };
        let state = Appearance::initialized(energy);
        assert_eq!(state, expected, "expected the file's [initialization]");
        assert_eq!(
            kept(state),
            expected,
            "expected the State at initialization to restore as saved"
        );
    }
}

#[test]
fn every_combined_frame_passes() {
    let (file, library) = read_file();
    let count = vector_file::for_each_case(&file.appearance_work, |work| run_work(work, &library));
    report(format_args!("{count} combined frames passed"));
}
