use super::{ceres_doors, open_rows, read_lock, samus, word};
use crate::replay::{
    Sources, appearance,
    compare::Observation,
    compared, data_failure,
    index::{Borrowed, Case, Start},
    movement, ordinary,
    readers::ExpectedCut,
    result::Outcome,
    runner,
};
use crate::source::WramWord;
use core::num::Wrapping;
use game::production::MovementContent;
use game::production::played;
use game::production::played::Inputs;
use game::production::played::samus::{GetawayInputs, GetawayPass};
use player::movement::{Getaway, TravelDistance};
use types::Parts;

const FLYBY_MODE: WramWord = WramWord {
    name: "Ridley flyby mode",
    offset: 0x0fa8,
};

const FLYBY_PICTURE_CURSOR: WramWord = WramWord {
    name: "Ridley flyby picture cursor",
    offset: 0x8026,
};

const HORIZONTAL_SLOWDOWN: WramWord = WramWord {
    name: "Samus horizontal slowdown",
    offset: 0x0a66,
};

const ROOM_CARRY: WramWord = WramWord {
    name: "Samus horizontal room carry",
    offset: 0x0b58,
};

const ROOM_CARRY_FRACTION: WramWord = WramWord {
    name: "Samus horizontal room carry fraction",
    offset: 0x0b56,
};

const VIEW_LEFT: WramWord = WramWord {
    name: "front layer view left",
    offset: 0x0911,
};

const HALF_WIDTH: WramWord = WramWord {
    name: "Samus sampled half-width",
    offset: 0x0afe,
};

const HALF_HEIGHT: WramWord = WramWord {
    name: "Samus sampled half-height",
    offset: 0x0b00,
};

struct Opportunity {
    geometry: game::production::world::MovementWorld,
    samus: Inputs,
    getaway: GetawayInputs,
    doors: Vec<actors::door::CeresDoor>,
}

const FLYBY_FLYING: u16 = 0xaa4f;
const FLYBY_LAST_PICTURE: u16 = 2 * 104;

fn input(wram: &[u8], content: &ordinary::Content) -> Result<Opportunity, Outcome> {
    let borrowed = movement::borrowed(wram, wram, content)?;
    if borrowed.is_in_cinematic() || borrowed.is_riding_elevator() {
        Err(data_failure(None, "scoped dry room movement"))
    } else {
        Ok(())
    }?;
    let seed = ordinary::HeldTurn::seed(wram, borrowed.items)?.at_seed(wram)?;
    let inputs = Inputs {
        held: borrowed.held,
        pressed: borrowed.pressed,
        parity: borrowed.parity,
        ..seed
    };
    Ok(Opportunity {
        geometry: borrowed.world,
        samus: inputs,
        getaway: getaway_inputs(wram)?,
        doors: ceres_doors::seed(wram, &content.assets.looks.door_program)?,
    })
}

fn getaway_inputs(wram: &[u8]) -> Result<GetawayInputs, Outcome> {
    let flyby = word(wram, FLYBY_MODE)?;
    let picture_cursor = word(wram, FLYBY_PICTURE_CURSOR)?;
    let slowdown = u8::try_from(word(wram, HORIZONTAL_SLOWDOWN)?)
        .ok()
        .and_then(player::movement::GetawaySlowdown::new)
        .ok_or_else(|| data_failure(None, "Samus horizontal slowdown range"))?;
    let carry = types::fixed(
        Wrapping(word(wram, ROOM_CARRY)?),
        word(wram, ROOM_CARRY_FRACTION)?,
    );
    Ok(GetawayInputs {
        energy: appearance::energy(wram)?,
        waiting: appearance::sounds_waiting(wram)?,
        view_left: Wrapping(word(wram, VIEW_LEFT)?),
        pass: match (flyby, picture_cursor) {
            (FLYBY_FLYING, FLYBY_LAST_PICTURE) => Some(GetawayPass::Due),
            _ => None,
        },
        slowdown,
        carry,
    })
}

fn phase(mode: Getaway) -> Result<Observation, Outcome> {
    Observation::encoded("movement.getaway-phase", &mode)
}

fn appearance_fields(fields: Vec<Observation>) -> impl Iterator<Item = Observation> {
    fields.into_iter().filter(is_appearance_field)
}

fn is_appearance_field(obs: &Observation) -> bool {
    matches!(
        obs.field.as_str(),
        "appearance.step" | "appearance.time-left"
    )
}

const LATEST: &str = "movement.getaway-latest-pose";
const OLDER: &str = "movement.getaway-older-pose";

fn recorded_pose(wram: &[u8], field: WramWord, label: &str) -> Result<Observation, Outcome> {
    let id = word(wram, field)?;
    let pose = data::assets::samus::map::key_of(data::pose::PoseId(id))
        .ok_or_else(|| data_failure(None, "getaway recorded pose"))?;
    movement::pose_observation(label, pose)
}

const BODY_X: &str = "movement.getaway-body-x";
const BODY_Y: &str = "movement.getaway-body-y";

fn body_fields(radius: types::Radius) -> [Observation; 2] {
    let types::Radius {
        x: Wrapping(x),
        y: Wrapping(y),
    } = radius;
    [
        Observation::quantity(BODY_X, i64::from(x)),
        Observation::quantity(BODY_Y, i64::from(y)),
    ]
}

const MOTION: [&str; 4] = [
    "movement.pose",
    "movement.position.x",
    "movement.position.y",
    "movement.base-speed",
];

fn expected(wram: &[u8], content: &appearance::Content) -> Result<ExpectedCut, Outcome> {
    let stage = phase(movement::getaway(wram)?)?;
    let motion = movement::expected(wram, &MOTION)?;
    let magnitude = types::fixed(
        Wrapping(word(wram, crate::source::SAMUS_Y_SPEED)?),
        word(wram, crate::source::SAMUS_Y_SUBSPEED)?,
    )
    .size();
    let vertical = fixed_quantity("movement.vertical_speed", magnitude);
    let latest = recorded_pose(wram, crate::source::SAMUS_PREV_POSE, LATEST)?;
    let older = recorded_pose(wram, crate::source::SAMUS_CHANGED_POSE, OLDER)?;
    let body = body_fields(types::Radius {
        x: Wrapping(word(wram, HALF_WIDTH)?),
        y: Wrapping(word(wram, HALF_HEIGHT)?),
    });
    let animation = appearance::animation_owner(wram, content)?.animation;
    let look = appearance_fields(appearance::initial(animation, content)?);
    let semantics: Vec<Observation> = std::iter::once(stage)
        .chain(motion)
        .chain([vertical, latest, older])
        .chain(body)
        .chain(look)
        .collect();
    let fields = semantics
        .iter()
        .cloned()
        .chain(movement::expected(wram, &movement::TRAVELS)?)
        .collect();
    Ok(ExpectedCut {
        fields,
        semantic_count: semantics.len(),
        semantics,
        output_count: movement::TRAVELS.len(),
        replies: 0,
    })
}

fn travel_quantity(
    direction: types::Heading,
    TravelDistance(distance): TravelDistance,
) -> Observation {
    fixed_quantity(movement::travel_field(direction), distance)
}

fn fixed_quantity(field: &str, Wrapping(value): types::Fixed) -> Observation {
    Observation::quantity(field, i64::from(value))
}

fn older_pose(pose: Option<player::pose::Pose>) -> Result<Observation, Outcome> {
    match pose {
        Some(selected) => movement::pose_observation(OLDER, selected),
        None => Ok(Observation {
            field: OLDER.to_owned(),
            bytes: Vec::new(),
        }),
    }
}

fn actual(
    state: &player::State,
    content: &appearance::Content,
    radius: types::Radius,
) -> Result<Vec<Observation>, Outcome> {
    let samus = &state.movement;
    let falling = samus.vertical.speed.size();
    let speed = samus.getaway.downward_speed().unwrap_or(falling);
    let moved = [
        phase(samus.getaway)?,
        movement::movement_pose(samus.pose)?,
        fixed_quantity("movement.position.x", samus.position.x),
        fixed_quantity("movement.position.y", samus.position.y),
        fixed_quantity("movement.base-speed", samus.run.speed),
        fixed_quantity("movement.vertical_speed", speed),
        movement::pose_observation(LATEST, samus.choices.latest)?,
        older_pose(samus.choices.before)?,
    ];
    let body = body_fields(radius);
    let look = appearance_fields(appearance::actual(&state.appearance, content)?);
    Ok(moved
        .into_iter()
        .chain(body)
        .chain(look)
        .chain(
            state
                .travelled
                .travels
                .iter()
                .map(|(way, &travel)| travel_quantity(way, travel)),
        )
        .collect())
}

struct GetawayContent<'a> {
    turn: player::PlayerContent<'a, MovementContent>,
    door_rules: actors::population::rules::Rules,
    door_program: &'a actors::door::DoorProgram,
}

struct Loaded {
    movement: ordinary::Content,
    movement_rules: player::movement::MovementRules,
    appearance_rules: player::appearance::AppearanceRules,
}

impl Loaded {
    fn content(&self) -> GetawayContent<'_> {
        GetawayContent {
            turn: player::PlayerContent {
                movement: &self.movement.movement,
                appearance: self.movement.appearance.model.content(),
                movement_rules: &self.movement_rules,
                appearance_rules: &self.appearance_rules,
            },
            door_rules: self.movement.assets.rooms.actors.population_rules(),
            door_program: &self.movement.assets.looks.door_program,
        }
    }
}

fn unarmed(wram: &[u8], start: u64) -> Result<(), Outcome> {
    if movement::getaway(wram)? == Getaway::Idle {
        Ok(())
    } else {
        Err(data_failure(Some(start), "getaway seed before arming"))
    }
}

fn seeded_replay(
    seed: oracle_record::FrameRecord,
    cuts: core::ops::RangeInclusive<u64>,
) -> Result<super::rows::Replay, Outcome> {
    let controller = super::Controller::seeded(&seed.wram)?;
    Ok(super::rows::Replay::new(super::rows::Playback::new(
        seed, controller, cuts,
    )))
}

fn saved_state(state: &player::State, prior: u64) -> Result<player::State, Outcome> {
    let bytes =
        canonical::try_to_bytes(state).map_err(|_| Outcome::CheckpointFailure { cut: prior })?;
    canonical::from_bytes(&bytes).map_err(|_| Outcome::CheckpointFailure { cut: prior })
}

fn advance(
    state: &mut player::State,
    input: &Opportunity,
    content: &GetawayContent<'_>,
    cut: u64,
) -> Result<player::movement::Outcome, Outcome> {
    let blocking = actors::population::roster::blocking(
        &input.doors,
        &content.door_rules,
        content.door_program,
    );
    let turn = played::samus::GetawayTurn {
        inputs: &input.samus,
        getaway: input.getaway,
        geometry: &input.geometry,
    };
    let stepped = played::samus::step_getaway(state, turn, &blocking, content.turn);
    stepped.map_err(|fault| Outcome::Unsupported {
        cut: Some(cut),
        dependency: format!("scoped getaway {}", crate::replay::failure_text(&fault)),
    })
}

fn body_radius(
    content: &ordinary::Content,
    current: &player::State,
) -> Result<types::Radius, Outcome> {
    content
        .movement
        .radius(current.movement.pose)
        .ok_or_else(|| data_failure(None, "getaway pose body"))
}

fn checkpoint_matches(
    cut: u64,
    [restored, live]: [&player::State; 2],
    [output, publication]: [&player::movement::Outcome; 2],
) -> Result<(), Outcome> {
    if restored != live || output != publication {
        Err(Outcome::CheckpointFailure { cut })
    } else {
        Ok(())
    }
}

pub(crate) fn run(
    case: &Case<Borrowed>,
    sources: &Sources,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Start::CacheCut { frame: start } = case.start else {
        return Err(data_failure(None, "scoped getaway start"));
    };
    let lock = read_lock(sources)?;
    let mut inputs = open_rows(sources, &lock, &case.row)?;
    let mut records = open_rows(sources, &lock, &case.row)?;
    let loaded = Loaded {
        movement: ordinary::Content::load(&sources.rom)?,
        movement_rules: player::movement::MovementRules::default(),
        appearance_rules: player::appearance::AppearanceRules::VANILLA,
    };
    let appearance = &loaded.movement.appearance;
    let content = loaded.content();
    let seed = inputs.record(start)?;
    let mut state = samus::seed(&seed.wram, appearance)?;
    unarmed(&seed.wram, start)?;
    let mut restored = runner::Continuations::new();
    let mut replay = seeded_replay(seed, start.saturating_add(1)..=case.end.cut_inclusive)?;
    for cut in replay.cuts() {
        let turn = replay.turn_at(&mut inputs, cut)?;
        let saved = saved_state(&state, cut.saturating_sub(1))?;
        let input = input(&turn.previous.wram, &loaded.movement)?;
        let body = body_radius(&loaded.movement, &state)?;
        let null = actual(&state, appearance, body)?;
        let publication = advance(&mut state, &input, &content, cut)?;
        let expected = expected(&records.record(cut)?.wram, appearance)?;
        compared(cut, &expected.fields, &actual(&state, appearance, body)?)?;
        result.record(&expected, &null, cut)?;
        for continuation in restored.held(saved) {
            let output = advance(continuation, &input, &content, cut)?;
            checkpoint_matches(cut, [continuation, &state], [&output, &publication])?;
        }
    }
    restored.finish(result)
}
