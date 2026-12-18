use super::compare::Observation;
use super::index::Case;
use super::intro_sources::{self, Join};
use super::played::platform::{Controller, finished, polled};
use super::readers::{
    ActualReader, AdmittedCase, CutTape, ExpectedCut, ExpectedReader, InputReader,
};
use super::result::Outcome;
use super::{Sources, appearance, data_failure, health_tail, movement, production_failure};
use crate::source::{self, WramWord};
use ::rooms::intro_rooms::state::{CollisionGrid, GridSize};
use core::num::Wrapping;
use data::assets::intro::{self, BACKED_CELLS};
use data::assets::samus::{
    key::{Dress, SpinSprite, Suit},
    map,
};
use data::level::{Block, cell};
use data::pose::PoseId;
use game::production::{
    Production, ProductionOutputs, Rules, SceneContent, SceneFrame, Selection as Systems, System,
    played::intro_rooms as rooms,
};

use hud::{Ammo, Selectable, Selection};
use import::rom::Rom;
use player::pose::Pose;
use projectiles as beam;
use types::{Pair, Position};

const ACTOR_FIELDS: usize = 18;

pub(crate) struct Inputs {
    first: u64,
    setup: rooms::Opportunity,
    completion: rooms::Opportunity,
}

impl Inputs {
    pub(crate) fn advance(
        &self,
        production: &mut Production,
        cut: u64,
    ) -> Result<ProductionOutputs, Outcome> {
        let input = if cut == self.first {
            self.setup
        } else {
            self.completion
        };
        production
            .advance(SceneFrame::IntroRooms(input).into())
            .map_err(|fault| production_failure(cut, fault))
    }
}

fn expected(record: &oracle_record::FrameRecord) -> Result<ExpectedCut, Outcome> {
    let wram = &record.wram;
    let (size, cells) = recorded_grid(wram)?;
    let mut fields = grid_fields(size, cells);
    fields.extend(ActorView::read(wram)?.observations());
    fields.push(clock(word(wram, source::NMI_FRAME_COUNTER_WORD)?));
    Ok(ExpectedCut {
        semantics: fields.clone(),
        semantic_count: fields.len(),
        fields,
        output_count: 0,
        replies: 0,
    })
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<AdmittedCase, Outcome> {
    let Some(Join::Room {
        scene: start,
        records,
    }) = &case.intro_join
    else {
        return Err(data_failure(None, "intro room sources"));
    };
    let start = *start;
    let lock = super::read_lock(sources)?;
    let (mut rows, seed) = intro_sources::origin(case, sources, &lock)?;
    let origin = seed.index;
    let first = origin
        .checked_add(1)
        .ok_or_else(|| data_failure(Some(origin), "intro first turn"))?;
    let last = records.qualify(&mut rows, first)?;
    let pending = rows.record(first)?;
    let done = rows.record(last)?;
    if !super::played::intro::waiting_for_room(&seed.wram, start)?
        || !finished(&seed)
        || finished(&pending)
        || !finished(&done)
    {
        return Err(data_failure(
            Some(origin),
            "intro page and interrupted setup",
        ));
    }
    if [pending.video_frame, done.video_frame]
        != [
            seed.video_frame.wrapping_add(1),
            seed.video_frame.wrapping_add(2),
        ]
    {
        return Err(data_failure(None, "intro room consecutive video cuts"));
    }
    let previous = &seed.wram;
    if start == rooms::Start::Fight {
        let latch = Controller::seeded(previous)?;
        if !polled(&seed) || latch.held != seed.pad.0 || latch.pressed == 0 {
            return Err(data_failure(Some(origin), "intro fight latched press"));
        }
    }
    let clock = word(previous, source::NMI_FRAME_COUNTER_WORD)?;
    let bytes = std::fs::read(&sources.rom).map_err(|_| data_failure(None, "player ROM file"))?;
    let rom = Rom::new(bytes).map_err(|_| data_failure(None, "player ROM pin"))?;
    let (content, appearance) = room_content(&sources.rom, &rom)?;
    let actor = actor(previous, &appearance)?;
    let missiles = ActorView::read(previous)?.missiles;
    let production_content = game::production::Content {
        movement: Some(Box::new(content.movement)),
        appearance: Some(Box::new(content.appearance)),
        scene: Some(SceneContent::IntroRooms(Box::new(content.rooms))),
        ..game::production::Content::default()
    };
    let seeded = rooms::Scoped::seed(actor, backed_grid(previous)?, clock);
    let production = Production::admit_world(
        seeded,
        Systems::from_fn(|system| system == System::Scene),
        production_content,
        Rules::default(),
    )
    .map_err(|_| data_failure(Some(origin), "intro room production admission"))?;
    let waiting = byte(previous, 0x0644)?.wrapping_sub(byte(previous, 0x0645)?) & 15;
    let setup = rooms::Opportunity {
        start: Some(start),
        cut: room_cut(&pending),
        pad: rooms::DemoPad::default(),
        phase: super::playback::room_entry_phase(&pending.wram)?,
        stock_at_start: super::hud::stock_at_start(&pending.wram)?,
        items: movement::items(word(previous, source::EQUIPPED_ITEMS)?),
        sounds_waiting: player::appearance::SoundsWaiting::new(waiting)
            .ok_or_else(|| data_failure(Some(origin), "appearance sound queue count"))?,
        charge: appearance::charge(previous)?,
        hurt: appearance::hurt(previous)?,
    };
    let completion = rooms::Opportunity {
        start: None,
        cut: room_cut(&done),
        ..setup
    };
    Ok(AdmittedCase {
        production,
        actual: ActualReader::IntroRooms { missiles },
        schedule: Vec::from([first, last]),
        inputs: InputReader::IntroRooms(Inputs {
            first,
            setup,
            completion,
        }),
        expected: ExpectedReader::RecordedCuts(CutTape {
            first,
            values: Vec::from([expected(&pending)?, expected(&done)?]),
        }),
    })
}

pub(crate) fn room_content(
    path: &std::path::Path,
    rom: &Rom,
) -> Result<(rooms::ScopedContent, appearance::Content), Outcome> {
    let assets = super::cartridge::from_rom(rom)?;
    let bad = || data_failure(None, "intro room collision content");
    let intro = &assets.scenes.intro_rooms;
    let flashbacks = game::content::loader::flashback_rooms(intro).map_err(|_| bad())?;
    let loader = game::content::loader::loader_content(&assets.rooms, flashbacks, |_| None)
        .map_err(|_| bad())?;
    let rooms = rooms::Content::new(&loader);
    let movement = movement::Content::load(path)?;
    let appearance = appearance::Content::from_rom(rom)?;
    Ok((
        rooms::ScopedContent {
            rooms,
            movement: movement.movement,
            appearance: appearance.appearance.clone(),
        },
        appearance,
    ))
}

pub(crate) fn actor(wram: &[u8], content: &appearance::Content) -> Result<rooms::Actor, Outcome> {
    let observed = ActorView::read(wram)?;
    let samus = super::played::samus::seed(wram, content)?;
    let mut shots = beam::State::reset(enum_map::EnumMap::from_fn(|_| Pair {
        x: beam::PixelFraction(0),
        y: beam::PixelFraction(0),
    }));
    shots.cooldown = beam::FrameWord(observed.cooldown);
    shots.count = beam::ShotCount(observed.shots);
    for (index, slot) in shots.slots.values_mut().enumerate() {
        let w = |at: usize| {
            raw_word(
                wram,
                at.saturating_add(index.saturating_mul(2)),
                "intro room prior shot slot",
            )
        };
        if w(0x0c40)? != 0 {
            return Err(Outcome::Unsupported {
                cut: None,
                dependency: "intro room active prior shot".into(),
            });
        }
        *slot = beam::ShotState::Free {
            trail: beam::FrameWord(w(0x0c90)?),
            retained_fraction: Pair {
                x: beam::PixelFraction(w(0x0b8c)?),
                y: beam::PixelFraction(w(0x0ba0)?),
            },
        };
    }
    Ok(rooms::Actor {
        samus,
        health: health_tail::decode(wram, None)?,
        shots: Box::new(shots),
        carry: rooms::ActorCarry {
            selection: match observed.selected {
                0 => Selection::None,
                1 => Selection::Item(Selectable::Ammo(Ammo::Missiles)),
                _ => return Err(data_failure(None, "intro room prior item selection")),
            },
            demo: observed.demo,
        },
        turns: player::intro_turns::IntroTurnsState {
            radius: observed.radius,
            poses: player::intro_turns::PoseHistory {
                last: pose(observed.prior_pose)?,
                older: pose(observed.older_pose)?,
            },
            previous_centre: observed.previous,
        },
    })
}

fn word(wram: &[u8], at: WramWord) -> Result<u16, Outcome> {
    at.read(wram).map_err(|_| data_failure(None, at.name))
}

fn raw_word(wram: &[u8], at: usize, name: &str) -> Result<u16, Outcome> {
    wram.get(at..)
        .and_then(<[u8]>::first_chunk::<2>)
        .copied()
        .map(u16::from_le_bytes)
        .ok_or_else(|| data_failure(None, name))
}

fn byte(wram: &[u8], at: usize) -> Result<u8, Outcome> {
    wram.get(at)
        .copied()
        .ok_or_else(|| data_failure(None, "intro room record byte"))
}

fn pose(id: u16) -> Result<Pose, Outcome> {
    map::key_of(PoseId(id)).ok_or_else(|| data_failure(None, "intro room prior pose"))
}

fn pose_id(pose: Pose) -> Result<u16, Outcome> {
    map::id_of(
        pose,
        Dress {
            spin: SpinSprite::Plain,
            suit: Suit::First,
        },
    )
    .map(|id| id.0)
    .ok_or_else(|| data_failure(None, "intro room played pose"))
}

fn recorded_grid(wram: &[u8]) -> Result<(GridSize, impl Iterator<Item = (u16, u8)> + '_), Outcome> {
    let size = GridSize {
        columns: word(wram, source::ROOM_WIDTH_IN_BLOCKS)?,
        rows: word(wram, source::ROOM_HEIGHT_IN_BLOCKS)?,
    };
    let words = source::LEVEL_DATA
        .read(wram)
        .ok()
        .and_then(|level| level.get(..BACKED_CELLS.saturating_mul(2)))
        .ok_or_else(|| data_failure(None, "level data mirror"))?;
    let marks = source::BTS
        .read(wram)
        .ok()
        .and_then(|marks| marks.get(..BACKED_CELLS))
        .ok_or_else(|| data_failure(None, "cell mark mirror"))?;
    let cells = words
        .as_chunks::<2>()
        .0
        .iter()
        .zip(marks)
        .map(|(&word, &mark)| (u16::from_le_bytes(word), mark));
    Ok((size, cells))
}

fn backed_grid(wram: &[u8]) -> Result<CollisionGrid, Outcome> {
    let (size, cells) = recorded_grid(wram)?;
    let cells = cells
        .map(|(word, mark)| intro::loaded_cell(Block::new(word, mark), mark))
        .collect::<Option<_>>()
        .ok_or_else(|| data_failure(None, "level data mirror"))?;
    Ok(CollisionGrid { size, cells })
}

fn grid(grid: &CollisionGrid) -> Result<Vec<Observation>, Outcome> {
    let cells = grid
        .cells
        .iter()
        .map(|cell| {
            let mark = cell::packed_mark(&cell.mark, None)
                .ok_or_else(|| data_failure(None, "intro room cell mark"))?;
            Ok((cell::word(cell.kind, cell.look), mark))
        })
        .collect::<Result<Vec<_>, Outcome>>()?;
    Ok(grid_fields(grid.size, cells))
}

fn grid_fields(size: GridSize, cells: impl IntoIterator<Item = (u16, u8)>) -> Vec<Observation> {
    let mut fields = Vec::from([
        Observation::quantity("intro-room.width", i64::from(size.columns)),
        Observation::quantity("intro-room.height", i64::from(size.rows)),
    ]);
    for (index, (word, mark)) in cells.into_iter().enumerate() {
        fields.push(Observation::quantity(
            format!("intro-room.cell.{index}"),
            i64::from(word),
        ));
        fields.push(Observation::quantity(
            format!("intro-room.mark.{index}"),
            i64::from(mark),
        ));
    }
    fields
}

fn clock(count: u16) -> Observation {
    Observation::quantity("intro-room.finished-frames", i64::from(count))
}

struct ActorView {
    centre: Position,
    previous: Position,
    pose: u16,
    prior_pose: u16,
    older_pose: u16,
    radius: types::Radius,
    step: u16,
    hold: u16,
    selected: u16,
    missiles: u16,
    energy: u16,
    demo: rooms::DemoPad,
    cooldown: u16,
    shots: u16,
}

impl ActorView {
    fn read(wram: &[u8]) -> Result<Self, Outcome> {
        let w = |at| raw_word(wram, at, "intro room actor");
        let position = |at: usize| {
            Ok(Position {
                x: types::fixed(Wrapping(w(at)?), w(at.saturating_add(2))?),
                y: types::fixed(Wrapping(w(at.saturating_add(4))?), w(at.saturating_add(6))?),
            })
        };
        Ok(Self {
            centre: position(0x0af6)?,
            previous: position(0x0b10)?,
            pose: w(0x0a1c)?,
            prior_pose: w(0x0a20)?,
            older_pose: w(0x0a24)?,
            radius: Pair {
                x: Wrapping(w(0x0afe)?),
                y: Wrapping(w(0x0b00)?),
            },
            step: w(0x0a96)?,
            hold: w(0x0a94)?,
            selected: w(0x09d2)?,
            missiles: w(0x09c6)?,
            energy: w(0x09c2)?,
            demo: rooms::DemoPad {
                held: movement::pad(w(0x0a84)?),
                pressed: movement::pad(w(0x0a86)?),
            },
            cooldown: w(0x0ccc)?,
            shots: w(0x0cce)?,
        })
    }

    fn observations(&self) -> [Observation; ACTOR_FIELDS] {
        [
            ("centre.x", i64::from(self.centre.x.0)),
            ("centre.y", i64::from(self.centre.y.0)),
            ("previous.x", i64::from(self.previous.x.0)),
            ("previous.y", i64::from(self.previous.y.0)),
            ("pose", i64::from(self.pose)),
            ("prior-pose", i64::from(self.prior_pose)),
            ("older-pose", i64::from(self.older_pose)),
            ("radius.x", i64::from(self.radius.x.0)),
            ("radius.y", i64::from(self.radius.y.0)),
            ("clip-step", i64::from(self.step)),
            ("clip-hold", i64::from(self.hold)),
            ("selected", i64::from(self.selected)),
            ("missiles", i64::from(self.missiles)),
            ("energy", i64::from(self.energy)),
            ("demo-held", i64::from(self.demo.held.0)),
            ("demo-pressed", i64::from(self.demo.pressed.0)),
            ("shot-cooldown", i64::from(self.cooldown)),
            ("shot-count", i64::from(self.shots)),
        ]
        .map(|(field, value)| Observation::quantity(format!("intro-room.actor.{field}"), value))
    }
}

pub(crate) fn actual(production: &Production, missiles: u16) -> Result<Vec<Observation>, Outcome> {
    let missing = || data_failure(None, "intro room owned scope");
    let world = production.world().ok_or_else(missing)?;
    let Some(game::ModeState::Intro(game::IntroState::Rooms(state))) = &world.mode else {
        return Err(missing());
    };
    let backed = state
        .grid()
        .ok_or_else(|| data_failure(None, "intro room mirror scope"))?;
    let mut fields = grid(backed)?;
    fields.extend(actor_fields(
        (
            world.movement.as_ref().ok_or_else(missing)?,
            world.appearance.as_ref().ok_or_else(missing)?,
            state.energy(),
        ),
        (&state.carry, &state.turns),
        world.projectiles.as_deref().ok_or_else(missing)?,
        missiles,
    )?);
    fields.push(clock(state.finished_frames));
    Ok(fields)
}

#[cfg(test)]
pub(crate) fn discovery_actor(wram: &[u8]) -> Result<(Position, rooms::DemoPad), Outcome> {
    let recorded = ActorView::read(wram)?;
    Ok((recorded.centre, recorded.demo))
}

fn actor_fields(
    (movement, appearance, energy): (
        &player::movement::Samus,
        &player::appearance::AppearanceState,
        types::WholeEnergy,
    ),
    (carry, turns): (&rooms::ActorCarry, &player::intro_turns::IntroTurnsState),
    shots: &beam::State,
    missiles: u16,
) -> Result<[Observation; ACTOR_FIELDS], Outcome> {
    let playhead = appearance.animation.playhead;
    let selected = match carry.selection {
        Selection::None => 0,
        Selection::Item(Selectable::Ammo(Ammo::Missiles)) => 1,
        Selection::Item(_) | Selection::OneShot(_) => {
            return Err(data_failure(None, "intro room played item selection"));
        }
    };
    Ok(ActorView {
        centre: movement.position,
        previous: turns.previous_centre,
        pose: pose_id(movement.pose)?,
        prior_pose: pose_id(turns.poses.last)?,
        older_pose: pose_id(turns.poses.older)?,
        radius: turns.radius,
        step: u16::from(playhead.step.0),
        hold: u16::from(playhead.time_left.0),
        selected,
        missiles,
        energy: energy.get(),
        demo: carry.demo,
        cooldown: shots.cooldown.0,
        shots: shots.count.0,
    }
    .observations())
}

pub(crate) fn opening_fields(
    actors: &game::production::played::front_end::Actors,
    wram: &[u8],
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    use types::supplies::Ammo;

    let raw = |address| raw_word(wram, address, "intro actor entry");
    let quantity = Observation::quantity;
    let started = raw(0x0a44)? != 0;
    let mut expected = Vec::from([quantity("intro-actor.started", i64::from(started))]);
    let mut actual = Vec::from([quantity(
        "intro-actor.started",
        i64::from(actors.rooms.is_some()),
    )]);
    if started {
        expected.push(quantity("intro-actor.protection", i64::from(raw(0x18a8)?)));
        expected.push(quantity("intro-actor.push-hold", i64::from(raw(0x18aa)?)));
        expected.extend(ActorView::read(wram)?.observations());
        expected.push(quantity(
            "intro-actor.cannon-delay",
            2_i64.saturating_sub(i64::from(raw(0x0aaa)?)),
        ));
        expected.push(recorded_controls(
            wram,
            "intro-actor.saved-buttons",
            0x0d82,
        )?);
    }
    if let Some(room) = &actors.rooms {
        actual.push(quantity(
            "intro-actor.protection",
            i64::from(room.actor.health.protection.get()),
        ));
        actual.push(quantity(
            "intro-actor.push-hold",
            i64::from(room.actor.samus.movement.knockback.time_left.get()),
        ));
        actual.extend(actor_fields(
            (
                &room.actor.samus.movement,
                &room.actor.samus.appearance,
                room.actor.health.energy.whole,
            ),
            (&room.actor.carry, &room.actor.turns),
            &room.actor.shots,
            actors.ammunition(Ammo::Missiles).count,
        )?);
        actual.push(quantity(
            "intro-actor.cannon-delay",
            i64::from(room.actor.samus.appearance.cannon.remaining()),
        ));
        let kept = actors
            .players_map()
            .ok_or_else(|| data_failure(None, "intro actor without the player's kept map"))?;
        actual.push(played_controls("intro-actor.saved-buttons", kept)?);
    }
    let health = actors
        .energy()
        .ok_or_else(|| data_failure(None, "intro actor energy"))?;
    let missiles = actors.ammunition(Ammo::Missiles);
    let super_missiles = actors.ammunition(Ammo::SuperMissiles);
    let power_bombs = actors.ammunition(Ammo::PowerBombs);
    let reserves = actors.reserves();
    let [owned_items, owned_beams] = game::exact::save_files::gear_words(&actors.owned);
    let [equipped_items, equipped_beams] = game::exact::save_files::gear_words(&actors.gear);
    for (field, address, value) in [
        ("intro-actor.current-energy", 0x09c2, health.count),
        ("intro-actor.energy-capacity", 0x09c4, health.capacity),
        ("intro-actor.current-missiles", 0x09c6, missiles.count),
        ("intro-actor.missile-capacity", 0x09c8, missiles.capacity),
        ("intro-actor.super-missiles", 0x09ca, super_missiles.count),
        (
            "intro-actor.super-missile-capacity",
            0x09cc,
            super_missiles.capacity,
        ),
        ("intro-actor.power-bombs", 0x09ce, power_bombs.count),
        (
            "intro-actor.power-bomb-capacity",
            0x09d0,
            power_bombs.capacity,
        ),
        ("intro-actor.reserve-energy", 0x09d6, reserves.count),
        ("intro-actor.reserve-capacity", 0x09d4, reserves.capacity),
        ("intro-actor.owned-items", 0x09a4, owned_items),
        ("intro-actor.equipped-items", 0x09a2, equipped_items),
        ("intro-actor.owned-beams", 0x09a8, owned_beams),
        ("intro-actor.equipped-beams", 0x09a6, equipped_beams),
    ] {
        expected.push(quantity(field, i64::from(raw(address)?)));
        actual.push(quantity(field, i64::from(value)));
    }
    expected.push(quantity(
        "intro-actor.moonwalk",
        i64::from(raw(0x09e4)? != 0),
    ));
    actual.push(quantity(
        "intro-actor.moonwalk",
        i64::from(bool::from(actors.entry.settings.moonwalk)),
    ));
    expected.push(recorded_controls(wram, "intro-actor.buttons", 0x09b2)?);
    actual.push(played_controls("intro-actor.buttons", actors.buttons())?);
    Ok((expected, actual))
}

fn recorded_controls(wram: &[u8], name: &str, address: usize) -> Result<Observation, Outcome> {
    let words = wram
        .get(address..address.saturating_add(14))
        .ok_or_else(|| data_failure(None, "intro actor control words"))?;
    Ok(Observation {
        field: name.to_owned(),
        bytes: words.to_vec(),
    })
}

fn played_controls(
    name: &str,
    controls: &types::save_files::ControlBindings,
) -> Result<Observation, Outcome> {
    let words =
        game::exact::save_files::control_words(controls).map_err(super::unencodable(None))?;
    Ok(Observation {
        field: name.to_owned(),
        bytes: words.into_iter().flat_map(u16::to_le_bytes).collect(),
    })
}

pub(crate) fn fight_shown(wram: &[u8]) -> Result<bool, Outcome> {
    Ok(raw_word(wram, 0x1a57, "intro fight visibility")? != 0)
}

pub(crate) fn populated(
    room: Option<rooms::Start>,
    content: &rooms::Content,
    wram: &[u8],
    native_room: Option<rooms::Start>,
) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
    let quantity = Observation::quantity;
    let mut expected = Vec::from([quantity(
        "intro-actor.shown",
        i64::from(native_room.is_some()),
    )]);
    let mut actual = Vec::from([quantity("intro-actor.shown", i64::from(room.is_some()))]);
    if let Some(native_room) = native_room {
        let width = word(wram, source::ROOM_WIDTH_IN_BLOCKS)?;
        let height = word(wram, source::ROOM_HEIGHT_IN_BLOCKS)?;
        let populated_rows = match native_room {
            rooms::Start::Discovery => 12,
            rooms::Start::Fight => 14,
        };
        let length = usize::from(width)
            .saturating_mul(populated_rows)
            .saturating_mul(2);
        let bytes = crate::source::LEVEL_DATA
            .read(wram)
            .ok()
            .and_then(|level| level.get(..length))
            .ok_or_else(|| data_failure(None, "intro room installed rectangle"))?;
        expected.push(quantity("intro-room.width", i64::from(width)));
        expected.push(quantity("intro-room.height", i64::from(height)));
        expected.push(Observation {
            field: "intro-room.populated".to_owned(),
            bytes: bytes.to_vec(),
        });
    }
    if let Some(room) = room {
        let opened = content.opened.of(room);
        actual.push(quantity("intro-room.width", i64::from(opened.size.columns)));
        actual.push(quantity("intro-room.height", i64::from(opened.size.rows)));
        actual.push(Observation {
            field: "intro-room.populated".to_owned(),
            bytes: opened
                .cells
                .iter()
                .flat_map(|cell| cell::word(cell.kind, cell.look).to_le_bytes())
                .collect(),
        });
    }
    Ok((expected, actual))
}

const fn room_cut(record: &oracle_record::FrameRecord) -> scenes::cut::CutEnd {
    if finished(record) {
        scenes::cut::CutEnd::Finished
    } else {
        scenes::cut::CutEnd::Unfinished
    }
}
