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
    AppearanceRefusal, AppearanceRules, AppearanceUpdate, BoostStage, CannonDelay, Charge,
    ChargeGlowPosition, Clip, ClipMarks, ClipProgress, ClipSlowdown, ColourSequences, Dash, Figure,
    FrameOutputs, FramePart, Frames, Hold, HurtCount, Inputs, Laps, LapsLeft, Liquid, MissingClip,
    MountedFrame, MoveEvent, Pace, Paces, PaletteOpportunity, PulseColours, Reading, ShownFrames,
    Step, VisorDelay, VisorStep, update,
};
use player::pose::{Action, ClipEnd, Gun, Legs, Sprite};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde::de::value::{Error, StrDeserializer};
use sound::{CueId, EffectOccasion, EffectOffer, SoundsWaiting};
use types::program::{self, Program};
use types::suit::Suit;
use types::{Fixed, Item, Membership, Set, WholeEnergy};
use types::{fixed, set_of};
use vector_file::NonEmpty;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Presence {
    Absent,
    Present,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ActivityState {
    Inactive,
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Drawn {
    Hidden,
    Visible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Preservation {
    AllowChange,
    Preserve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CannonReadiness {
    Waiting,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum CheckpointRestore {
    Keep,
    Restore,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum BodyLookup {
    Found,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Submission {
    Skipped,
    Submitted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum DrawingPass {
    Continues,
    Suspended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Preparation {
    Waiting,
    Prepared,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum EnergyChange {
    Kept,
    Fell,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    #[serde(rename = "append")]
    _ordinary_appends: serde::de::IgnoredAny,
    initialization: Initialization,
    paces: PacesTable,
    clips: BTreeMap<String, ClipTable>,
    vector: NonEmpty<Vector>,
    opportunity: NonEmpty<OpportunityVector>,
    appearance_work: NonEmpty<AppearanceWork>,
    cannon_readiness: NonEmpty<cannon_vectors::CannonHistory>,
    ordinary_dry_colours: colour_vectors::ColourVectors,
    hurt_colours: NonEmpty<hurt_vectors::HurtVector>,
    drawn_energy: NonEmpty<hurt_vectors::DrawnEnergyVector>,
    elevator_body: NonEmpty<elevator_vectors::ElevatorVector>,
    protection_flicker: NonEmpty<flicker_vectors::FlickerVector>,
    wall_jump_dust: NonEmpty<dust_vectors::DustVector>,
    body_picture: NonEmpty<body_vectors::BodyPictureVector>,
    push_at_draw: NonEmpty<body_vectors::PushVector>,
    passage_body: NonEmpty<body_vectors::PassageVector>,
    recoil_restart: NonEmpty<reach_vectors::RecoilVector>,
    elevator_reach: NonEmpty<reach_vectors::ReachVector>,
    dash_from_moves: NonEmpty<reach_vectors::DashVector>,
    dust_arrival: NonEmpty<touchdown_vectors::ArrivalVector>,
    touchdown_atmosphere: NonEmpty<touchdown_vectors::AtmosphereVector>,
    intro_placement: NonEmpty<reach_vectors::PlacementVector>,
    program_look: NonEmpty<program_look_vectors::ProgramLookVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Initialization {
    step: u8,
    left: u8,
    stage: u8,
    laps: u8,
    kept: Action,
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
    steps: NonEmpty<program::Step<AppearanceProgram>>,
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
#[serde(deny_unknown_fields)]
struct RulesTable {
    breathing_threshold: Option<u16>,
    restart_frames: Option<u8>,
    fast_fall_speed: Option<[u16; 2]>,
    fast_fall_frames: Option<u8>,
    rising_frames: Option<u8>,
    laps_per_stage: Option<[u8; 5]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AheadTable {
    end: Option<ClipEnd>,
    #[serde(default)]
    turned_far: player::appearance::SpinTurn,
}

impl Default for AheadTable {
    fn default() -> Self {
        Self {
            end: None,
            turned_far: player::appearance::SpinTurn::NotFarEnough,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    #[serde(default)]
    step: u8,
    #[serde(default)]
    left: u8,
    #[serde(default)]
    stage: u8,
    #[serde(default)]
    laps: u8,
    kept: Option<Action>,
    cannon_delay: Option<u8>,
    visor_delay: Option<u8>,
    visor_step: Option<u8>,
    charge_glow_position: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    step: u8,
    left: u8,
    stage: u8,
    laps: u8,
    kept: Option<Action>,
    cannon_delay: Option<u8>,
    visor_delay: Option<u8>,
    visor_step: Option<u8>,
    charge_glow_position: Option<u8>,
    #[serde(default)]
    sounds: Vec<CueId>,
}

struct NamedMemory {
    cannon_delay: Option<u8>,
    visor_delay: Option<u8>,
    visor_step: Option<u8>,
    charge_glow_position: Option<u8>,
}

impl NamedMemory {
    fn over(self, base: Appearance) -> Appearance {
        Appearance {
            cannon: match self.cannon_delay {
                Some(frames) => cannon_delay(frames),
                None => base.cannon,
            },
            colours: ColourSequences {
                visor_delay: match self.visor_delay {
                    Some(delay) => VisorDelay::new(delay),
                    None => base.colours.visor_delay,
                },
                visor_step: match self.visor_step {
                    Some(step) => VisorStep::new(step),
                    None => base.colours.visor_step,
                },
                charge_glow_position: match self.charge_glow_position {
                    Some(position) => ChargeGlowPosition::new(position),
                    None => base.colours.charge_glow_position,
                },
            },
            ..base
        }
    }
}

fn cannon_delay(frames: u8) -> CannonDelay {
    let delay = CannonDelay::new(frames);
    assert_ne!(
        delay, None,
        "expected a cannon delay of 0 to 2 frames, found {frames}"
    );
    delay.unwrap()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, default)]
struct VectorInputs {
    pose: Figure,
    clip: Option<String>,
    pose_after: Option<Figure>,
    clip_after: Option<String>,
    energy: u16,
    items: Vec<Item>,
    dash: Dash,
    submerged: player::appearance::Submersion,
    run_held: player::appearance::ButtonHold,
    handed_over: player::movement::AnimationHandover,
    standing_restarts: Presence,
    wall_jump_readied: Presence,
    heading_down: player::appearance::DrawVerticalHeading,
    step_slowdown: u8,
    start_slowdown: u8,
    vertical_speed: Speed,
    sounds_waiting: u8,
    cinematic: player::movement::MovementCinematic,
    boss: ActivityState,
    special_colours: player::appearance::TimedSpecialColour,
    shoot_held: player::appearance::ButtonHold,
    charge: u16,
    prepared: Preparation,
}

const DEFAULT_ENERGY: u16 = 99;
#[derive(Clone, Copy, Deserialize)]
enum Speed {
    Down([u16; 2]),
    Up([u16; 2]),
}

impl Speed {
    fn fixed(self) -> Fixed {
        match self {
            Self::Down([whole, sub]) => fixed(Wrapping(whole), sub),
            Self::Up([whole, sub]) => -fixed(Wrapping(whole), sub),
        }
    }
}

impl Default for VectorInputs {
    fn default() -> Self {
        Self {
            pose: upright(Action::Still),
            clip: None,
            pose_after: None,
            clip_after: None,
            energy: DEFAULT_ENERGY,
            items: Vec::new(),
            dash: Dash::Off,
            submerged: player::appearance::Submersion::AboveLiquid,
            run_held: player::appearance::ButtonHold::Released,
            handed_over: player::movement::AnimationHandover::NoHandover,
            standing_restarts: Presence::Absent,
            wall_jump_readied: Presence::Absent,
            heading_down: player::appearance::DrawVerticalHeading::UpOrStill,
            step_slowdown: 0,
            start_slowdown: 0,
            vertical_speed: Speed::Down([0, 0]),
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
    sounds: Vec<CueId>,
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
    sounds: Vec<CueId>,
    contact: Presence,
    after: After,
}

fn named<T: DeserializeOwned>(name: &str) -> T {
    let member = T::deserialize(StrDeserializer::<Error>::new(name));
    assert_eq!(
        member.as_ref().err().map(ToString::to_string),
        None,
        "expected the name of a member, found {name:?}"
    );
    member.unwrap()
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
        Some(label) => Reading::Read(named(label)),
        None => Reading::Read(Suit::Power),
    }
}

const fn upright(action: Action) -> Figure {
    Figure {
        pose: player::pose::Pose {
            body: player::pose::Body::Upright,
            action,
            facing: types::Facing::Right,
            aim: player::pose::Aim::Forward,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: Sprite::Plain,
    }
}

fn hold(frames: u8) -> Hold {
    let hold = Hold::new(frames);
    assert_ne!(
        hold, None,
        "expected a hold of 1 to 127 frames, found {frames}"
    );
    hold.unwrap()
}

fn shown(frames: u8) -> ShownFrames {
    let shown = ShownFrames::new(frames);
    assert_ne!(
        shown, None,
        "expected 1 to 126 frames shown, found {frames}"
    );
    shown.unwrap()
}

fn slowdown(frames: u8) -> ClipSlowdown {
    let slowdown = ClipSlowdown::new(frames);
    assert_ne!(
        slowdown, None,
        "expected a slowdown of 0 to 3 frames, found {frames}"
    );
    slowdown.unwrap()
}

fn rules(given: &RulesTable) -> AppearanceRules {
    let game = AppearanceRules::VANILLA;
    AppearanceRules {
        breathing_threshold: match given.breathing_threshold {
            Some(threshold) => threshold,
            None => game.breathing_threshold,
        },
        restart_frames: match given.restart_frames {
            Some(frames) => shown(frames),
            None => game.restart_frames,
        },
        fast_fall_speed: match given.fast_fall_speed {
            Some([whole, sub]) => fixed(Wrapping(whole), sub),
            None => game.fast_fall_speed,
        },
        fast_fall_frames: match given.fast_fall_frames {
            Some(frames) => shown(frames),
            None => game.fast_fall_frames,
        },
        rising_frames: match given.rising_frames {
            Some(frames) => shown(frames),
            None => game.rising_frames,
        },
        laps_per_stage: match given.laps_per_stage {
            Some(laps) => EnumMap::from_array(laps.map(stage_laps)),
            None => game.laps_per_stage,
        },
    }
}

fn stage_laps(count: u8) -> Laps {
    let laps = Laps::new(count);
    assert_ne!(
        laps, None,
        "expected a stage of 1 lap or more, found {count}"
    );
    laps.unwrap()
}

struct StepFrame {
    step: Step,
    frame: MountedFrame,
}

fn clip(table: &ClipTable, frames: Vec<StepFrame>) -> Clip {
    let program = Program(table.steps.iter().cloned().collect());
    let marks = ClipMarks {
        kick: table.kick.map(Step),
        fast_fall: table.fast_fall.map(Step),
        rising: table.rising.map(Step),
        contacts: table.contacts.iter().copied().map(Step).collect(),
    };
    let mut clip = Clip::new(program, marks);
    for StepFrame { step, frame } in frames {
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
        stage: BoostStage::ALL
            .get(usize::from(stage))
            .copied()
            .expect("a boost stage"),
        laps_left: LapsLeft::WithoutBooster,
    };
    let Some(lap_count) = Laps::new(laps) else {
        return without_booster;
    };
    Animation {
        laps_left: LapsLeft::WithBooster(lap_count),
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
    let energy = WholeEnergy::new(count);
    assert_ne!(
        energy, None,
        "expected an energy of 0 to 32767, found {count}"
    );
    energy.unwrap()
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
        kept_action: given.kept.unwrap_or(Action::Still),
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
    memory.over(Appearance {
        animation: animation(given.step, given.left, given.stage, given.laps),
        kept_action: match given.kept {
            Some(kept) => kept,
            None => before.kept_action,
        },
        ..before
    })
}

fn frame(given: &VectorInputs, mut parts: Set<FramePart>) -> AppearanceFrame {
    if given.prepared == Preparation::Prepared {
        parts.insert(FramePart::Preparation);
    }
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

fn try_update(
    state: Appearance,
    frame: &AppearanceFrame,
    content: &VectorContent,
) -> Result<AppearanceUpdate, AppearanceRefusal> {
    update(
        state,
        player::appearance::AppearanceTurn {
            frame,
            sound: player::appearance::BoostSound::Observed(SoundsWaiting::NONE),
        },
        content,
        &AppearanceRules::VANILLA,
    )
}

#[derive(Clone, Copy)]
struct ObservedStart {
    state: Appearance,
    waiting: SoundsWaiting,
}

fn play_observing(
    start: ObservedStart,
    frame: &AppearanceFrame,
    content: &VectorContent,
    rules: &AppearanceRules,
) -> AppearanceUpdate {
    let AppearanceUpdate { after, outputs } = update(
        kept(start.state),
        player::appearance::AppearanceTurn {
            frame,
            sound: player::appearance::BoostSound::Observed(start.waiting),
        },
        content,
        rules,
    )
    .expect("appearance refused");
    AppearanceUpdate {
        after: kept(after),
        outputs,
    }
}

fn play(
    state: Appearance,
    frame: &AppearanceFrame,
    content: &VectorContent,
    rules: &AppearanceRules,
) -> AppearanceUpdate {
    let start = ObservedStart {
        state,
        waiting: SoundsWaiting::NONE,
    };
    play_observing(start, frame, content, rules)
}

struct FigureClip {
    figure: Figure,
    clip: Clip,
}

fn clip_for(figure: Figure, clip: &Clip) -> FigureClip {
    FigureClip {
        figure,
        clip: clip.clone(),
    }
}

struct VectorContent {
    clips: Vec<FigureClip>,
    paces: Paces,
    pulse_colours: PulseColours,
}

impl AppearanceContent for VectorContent {
    fn clip(&self, figure: &Figure) -> Option<&Clip> {
        self.clips
            .iter()
            .find(|row| &row.figure == figure)
            .map(|row| &row.clip)
    }

    fn paces(&self) -> &Paces {
        &self.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        &self.pulse_colours
    }
}

struct Library {
    clips: BTreeMap<String, Clip>,
    paces: Paces,
    pulse_colours: PulseColours,
}

impl Library {
    fn clip(&self, name: &str) -> &Clip {
        let clip = self.clips.get(name);
        assert_ne!(clip, None, "expected a clip named {name}");
        clip.unwrap()
    }

    fn without_clips(&self) -> VectorContent {
        self.content(Vec::new())
    }

    fn content(&self, clips: Vec<FigureClip>) -> VectorContent {
        VectorContent {
            clips,
            paces: self.paces.clone(),
            pulse_colours: self.pulse_colours,
        }
    }
}

struct AppearanceVectors {
    file: VectorFile,
    library: Library,
}

fn read_file() -> AppearanceVectors {
    let file: VectorFile = vector_file::load("samus-appearance").expect("the vector file reads");
    let clips = file
        .clips
        .iter()
        .map(|(name, table)| (name.clone(), clip(table, Vec::new())))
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
    AppearanceVectors { file, library }
}

const PARAMETERS: [&str; 5] = [
    "Breathing",
    "StandingRestart",
    "FastFall",
    "RisingHold",
    "BoostStages",
];

fn inputs(given: &VectorInputs) -> Inputs {
    let start = given.pose;
    let moves = Set::from_fn(|event| match event {
        MoveEvent::StandingRestart => given.standing_restarts == Presence::Present,
        MoveEvent::WallJumpReadied => given.wall_jump_readied == Presence::Present,
        MoveEvent::HandedOver => {
            given.handed_over == player::movement::AnimationHandover::HandedOver
        }
        MoveEvent::PushStarted | MoveEvent::ForcedRecoil => false,
    });
    let items: Set<Item> = given.items.iter().copied().collect();
    let activities = Set::from_fn(|activity| match activity {
        Activity::Cinematic => given.cinematic == player::movement::MovementCinematic::Active,
        Activity::Boss => given.boss == ActivityState::Active,
        Activity::SpecialColourTime => {
            given.special_colours == player::appearance::TimedSpecialColour::Active
        }
    });
    Inputs {
        figure: start,
        figure_after: given.pose_after.unwrap_or(start),
        moves,
        dash: given.dash,
        run_held: given.run_held,
        heading_down: given.heading_down,
        vertical_speed: given.vertical_speed.fixed(),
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
    let waiting = SoundsWaiting::new(count);
    assert_ne!(
        waiting, None,
        "expected 0 to 15 sounds waiting, found {count}"
    );
    waiting.unwrap()
}

fn charge(frames: u16) -> Charge {
    let charge = Charge::new(frames);
    assert_ne!(
        charge, None,
        "expected a charge of 0 to 32767 frames, found {frames}"
    );
    charge.unwrap()
}

enum ClipRole {
    Starting,
    Following,
}

fn moving_content(id: &str, given: &VectorInputs, library: &Library) -> VectorContent {
    let inputs = inputs(given);
    if inputs.figure == inputs.figure_after {
        assert_eq!(
            given.clip_after, None,
            "{id}: expected one clip for one figure"
        );
    }
    let following_name = given.clip_after.as_deref().or(given.clip.as_deref());
    let starting_name = given.clip.as_deref();
    let clips = [ClipRole::Starting, ClipRole::Following]
        .into_iter()
        .filter_map(|role| match role {
            ClipRole::Starting => Some(clip_for(inputs.figure, library.clip(starting_name?))),
            ClipRole::Following => {
                Some(clip_for(inputs.figure_after, library.clip(following_name?)))
            }
        })
        .collect();
    library.content(clips)
}

fn asked(outputs: &FrameOutputs) -> Vec<CueId> {
    outputs.offers().map(usual_cue).collect()
}

fn usual_cue(offer: EffectOffer) -> CueId {
    assert_eq!(offer.occasion, EffectOccasion::Usual, "{:?}", offer.cue);
    offer.cue
}

fn check_ahead(
    vector: &Vector,
    before: Appearance,
    frame: &AppearanceFrame,
    content: &VectorContent,
) {
    let ahead = Ahead {
        end: vector.ahead.end,
        spin_turn: vector.ahead.turned_far,
    };
    assert_eq!(
        Ahead::of(&kept(before), frame.inputs.figure, content),
        Ok(ahead),
        "{}: expected the read-ahead samus-movement asks before its step",
        vector.id
    );
}

#[derive(Debug, PartialEq, Eq)]
struct MovedLook {
    after: Appearance,
    sounds: Vec<CueId>,
    contact: Option<player::appearance::GraphicalContact>,
    dry_colours:
        Option<Result<player::appearance::DryColourReset, player::appearance::Unrecognized>>,
}

impl MovedLook {
    fn observed(update: &AppearanceUpdate) -> Self {
        Self {
            after: update.after,
            sounds: asked(&update.outputs),
            contact: update.outputs.contact,
            dry_colours: update.outputs.dry_colours,
        }
    }

    fn expected(vector: &Vector, before: Appearance) -> Self {
        Self {
            after: after_state(&vector.after, before),
            sounds: vector.after.sounds.clone(),
            contact: None,
            dry_colours: None,
        }
    }
}

fn run(vector: &Vector, library: &Library) -> Result<(), String> {
    let given = &vector.inputs;
    assert_eq!(
        given.prepared,
        Preparation::Waiting,
        "{}: expected a vector to have her moves alone",
        vector.id
    );
    let content = moving_content(&vector.id, given, library);
    let before = before_state(&vector.before, untouched());
    let frame = frame(given, set_of([FramePart::Movement]));
    check_ahead(vector, before, &frame, &content);
    let actual = MovedLook::observed(&play_observing(
        ObservedStart {
            state: before,
            waiting: sounds_waiting(given.sounds_waiting),
        },
        &frame,
        &content,
        &rules(&vector.rules),
    ));
    let expected = MovedLook::expected(vector, before);
    if expected == actual {
        cannon_kept(vector, before, actual.after)
    } else {
        Err(format!(
            "{} ({}):\n  expected {expected:?}\n  actual   {actual:?}",
            vector.id, vector.source
        ))
    }
}

fn cannon_kept(vector: &Vector, before: Appearance, after: Appearance) -> Result<(), String> {
    if before.cannon.can_follow() == after.cannon.can_follow() {
        Ok(())
    } else {
        Err(format!(
            "{} ({}): movement changed cannon readiness from {:?} to {:?}",
            vector.id, vector.source, before.cannon, after.cannon
        ))
    }
}

#[test]
fn every_vector_passes() {
    let AppearanceVectors { file, library } = read_file();
    let count = vector_file::check_cases(file.vector.iter().map(|vector| run(vector, &library)))
        .expect("every vector case passes");
    assert_eq!(count, file.vector.len());
}

fn unparameterised(vector: &Vector) -> Vec<String> {
    vector
        .entries
        .iter()
        .filter(|entry| !PARAMETERS.contains(&entry.as_str()))
        .map(|entry| format!("{}: {entry}", vector.id))
        .collect()
}

#[test]
fn every_adjusted_vector_exercises_parameters() {
    let AppearanceVectors { file, .. } = read_file();
    let fixed: Vec<String> = file
        .vector
        .iter()
        .filter(|vector| rules(&vector.rules) != AppearanceRules::VANILLA)
        .flat_map(unparameterised)
        .collect();
    assert_eq!(
        fixed.len(),
        0,
        "expected adjusted vectors to exercise parameters alone, found {fixed:?}"
    );
}

#[test]
fn a_figure_with_no_clip_is_given_back() {
    let AppearanceVectors { library, .. } = read_file();
    let given = VectorInputs {
        pose: upright(Action::Still),
        pose_after: Some(upright(Action::TakingOff)),
        ..VectorInputs::default()
    };
    let frame = frame(&given, set_of([FramePart::Movement]));
    let none = library.without_clips();
    let state = initialized();
    assert_eq!(
        try_update(state, &frame, &none),
        Err(AppearanceRefusal::Clip(MissingClip(frame.inputs.figure))),
        "expected the starting figure missing"
    );
    assert_eq!(
        Ahead::of(&state, frame.inputs.figure, &none),
        Err(MissingClip(frame.inputs.figure)),
        "expected the read-ahead's figure missing"
    );
    let only_start = library.content(Vec::from([clip_for(
        frame.inputs.figure,
        library.clip("stand"),
    )]));
    assert_eq!(
        try_update(state, &frame, &only_start),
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
    if let Some(contact) = outputs.contact {
        check_run_contact(contact, frame, at_start, id);
    }
}

fn check_run_contact(
    contact: player::appearance::GraphicalContact,
    frame: &AppearanceFrame,
    at_start: Animation,
    id: &str,
) {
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
    let AppearanceUpdate { after, outputs } = play_observing(
        ObservedStart {
            state: before,
            waiting: sounds_waiting(given.sounds_waiting),
        },
        &frame,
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
        vector.expected.contact == Presence::Present,
        "{id}: expected the graphical contact as `expected` gives it"
    );
    assert_eq!(
        asked(&outputs),
        vector.expected.sounds.clone(),
        "{id}: expected the sounds as `expected` gives them, in order"
    );
    check_contact(&outputs, &frame, before.animation, id);
}

#[test]
fn every_sound_opportunity_passes() {
    let AppearanceVectors { file, library } = read_file();
    let count = vector_file::for_each_case(&file.opportunity, |vector| {
        assert_eq!(
            vector.after.sounds.len(),
            0,
            "{}: expected the sounds under `expected`",
            vector.id
        );
        run_opportunity(vector, &library);
    })
    .expect("the vector suite contains cases");
    assert_eq!(count, file.opportunity.len());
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
        assert_eq!(
            parts.membership(part),
            Membership::Absent,
            "{id}: expected {part:?} once"
        );
        parts.insert(part);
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
    let AppearanceUpdate { after, outputs } = play_observing(
        ObservedStart {
            state: before,
            waiting: sounds_waiting(work.inputs.sounds_waiting),
        },
        &frame,
        &content,
        &AppearanceRules::VANILLA,
    );
    assert_eq!(
        work.after.sounds.len(),
        0,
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
        work.sounds.clone(),
        "{id}: expected every request `sounds` gives, in order"
    );
    assert_eq!(
        outputs.contact.is_some(),
        work.contact == Presence::Present,
        "{id}: expected the graphical contact `contact` gives"
    );
    check_contact(&outputs, &frame, before.animation, id);
}

#[test]
fn her_state_at_initialization_is_the_files() {
    let AppearanceVectors { file, .. } = read_file();
    let given = &file.initialization;
    let DustAtInitialization::None = given.dust;
    for energy in [
        WholeEnergy::ZERO,
        whole_energy(DEFAULT_ENERGY),
        WholeEnergy::MAX,
    ] {
        let expected = Appearance {
            animation: animation(given.step, given.left, given.stage, given.laps),
            kept_action: given.kept,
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
    let AppearanceVectors { file, library } = read_file();
    let count = vector_file::for_each_case(&file.appearance_work, |work| run_work(work, &library))
        .expect("the vector suite contains cases");
    assert_eq!(count, file.appearance_work.len());
}

#[test]
fn clip_rows_and_poses_require_structured_input() {
    for bad in [
        r#"steps = ["7", "again 0"]"#,
        "steps = []",
        "steps = [{ Show = { hold = 0 } }]",
        "steps = [{ Family = { Again = 256 } }]",
    ] {
        assert_ne!(
            toml::from_str::<ClipTable>(bad).err(),
            None,
            "malformed clip rows"
        );
    }
    let clip: ClipTable =
        toml::from_str("steps = [{ Show = { hold = 7 } }, { Family = { Again = 0 } }]").unwrap();
    assert_eq!(clip.steps.len(), 2);
    assert_ne!(
        toml::from_str::<VectorInputs>(r#"pose = "Upright Running Right Forward""#).err(),
        None,
        "pose needs structured input"
    );
}
