//! Runs every vector of the spec's vector file through the model, refusing any key it doesn't
//! know, and checks the catalogue against the vectors.

#![cfg(test)]

use core::num::Wrapping;

use enum_map::EnumMap;
use screens_blackout::catalogue::{BehaviourId, behaviour};
use screens_blackout::{
    Cut, PassSprite, Reach, Request, RoomPass, RoomWork, SoundChannel, Surroundings, advance,
};
use serde::Deserialize;
use types::ceres_blackout::{
    BlackoutLevel, BlackoutLight, BlackoutPhase, BlackoutState, BlackoutTimer, CarriedRun,
    CountdownRuns, FinishedPasses, FlightRoute, Health, Mover, OrdinaryHudInputs, PreparedPicture,
    PublishedPicture, RoomName, ShaftStage, StatusBarFrames, StatusBarStock, TimerActivity,
    TimerCentiseconds, TimerSprite, WaitPasses, WorkPass,
};
use types::options::Language;
use types::save_files::{ExploredCells, ReserveMode, Supply};
use types::{Checked, Colour, Facing, PALETTE_SLOTS, Pair, Palette, WholeEnergy};

/// An invented escape time for fixtures that state none.
const INVENTED_TIME: u32 = 4_321;
/// An invented energy and capacity for fixtures that state none.
const INVENTED_ENERGY: u16 = 99;
/// The invented colours the fixture's last publication left, where it names none.
const INVENTED_COLOURS: &str = "Colours-0";
/// The invented colours each publication in a vector shows.
const PUBLISHED_COLOURS: &str = "Colours-1";
/// The prefix of a colours name; the number after it is every colour's bits.
const COLOURS_PREFIX: &str = "Colours-";
/// The vectors' level for forced blank.
const BLANK: u8 = 0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: Snapshot,
    takes: Vec<Take>,
    input: Option<Input>,
    after: Snapshot,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    phase: Option<String>,
    hold: Option<u8>,
    timer: Option<u32>,
    light: Option<u8>,
    published_light: Option<u8>,
    finished: Option<u16>,
    room_work: Option<usize>,
    target: Option<String>,
    timer_visible: Option<bool>,
    shaft_rotates: Option<bool>,
    final_room_published: Option<bool>,
    pending_timer_pieces: Option<Vec<u16>>,
    displayed_timer_pieces: Option<Vec<u16>>,
    events: Option<Vec<String>>,
    hud_count: Option<u8>,
    energy: Option<u16>,
    capacity: Option<u16>,
    language: Option<String>,
    colours: Option<String>,
    ordinary: Option<Ordinary>,
    random_draws: Option<u32>,
    play_frames: Option<u32>,
    save_completions: Option<usize>,
    clock: Option<String>,
    sprite_order: Option<Vec<String>>,
    hud_drawn: Option<bool>,
    hud_held: Option<bool>,
    hud_energy: Option<u16>,
    hud_frame: Option<u8>,
    hud_finished: Option<u16>,
    hud_carried: Option<Ordinary>,
    hud_events: Option<Vec<String>>,
    carried: Option<Carried>,
}

/// The HUD inputs the last ordinary frame left, as far as a vector lists them.
#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
struct Ordinary {
    capacity: Option<u16>,
    reserve: Option<u16>,
    reserve_automatic: Option<bool>,
    missiles: Option<[u16; 2]>,
    position: Option<[u16; 2]>,
    room: Option<String>,
}

/// What the dispatch hands the explosion, as far as a vector lists it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Carried {
    finished: Option<u16>,
    energy: Option<u16>,
    capacity: Option<u16>,
    subtitles: Option<String>,
    destination: Option<String>,
    sprites: Option<Vec<u16>>,
    colours: Option<String>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct Input {
    reached: bool,
    drawn_timer: u32,
}

#[derive(Deserialize, Clone, Copy, Debug)]
enum Take {
    Begin,
    Publish,
    Interrupt,
    VblankEnded,
    SaveFinished,
    Restore,
}

fn energy(count: u16) -> WholeEnergy {
    WholeEnergy::new(count).expect("a whole-energy count")
}

fn palette(name: &str) -> Palette {
    let bits = name
        .strip_prefix(COLOURS_PREFIX)
        .and_then(|number| number.parse().ok())
        .and_then(Colour::new)
        .unwrap_or_else(|| panic!("unknown colours {name}"));
    Palette([bits; PALETTE_SLOTS])
}

fn ordinary_hud(ordinary: Option<&Ordinary>) -> OrdinaryHudInputs {
    let given = ordinary.cloned().unwrap_or_default();
    let [count, most] = given.missiles.unwrap_or([0, 0]);
    let mut ammunition = EnumMap::from_fn(|_| Supply {
        current: 0,
        maximum: 0,
    });
    ammunition[types::save_files::Ammunition::Missiles] = Supply {
        current: count,
        maximum: most,
    };
    let [x, y] = given.position.unwrap_or([0, 0]);
    OrdinaryHudInputs {
        capacity: energy(given.capacity.unwrap_or(INVENTED_ENERGY)),
        reserve: energy(given.reserve.unwrap_or(0)),
        reserve_mode: if given.reserve_automatic.unwrap_or(false) {
            ReserveMode::Automatic
        } else {
            ReserveMode::Manual
        },
        ammunition,
        stock: StatusBarStock(0),
        facing: Facing::Right,
        position: Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        },
        room: RoomName(given.room.unwrap_or_else(|| "Invented".to_owned())),
        map: ExploredCells::zeroed(),
        mini_map_runs: false,
        mini_map_off: false,
    }
}

fn check_ordinary(id: &str, want: &Ordinary, got: &OrdinaryHudInputs) {
    let missiles = got.ammunition[types::save_files::Ammunition::Missiles];
    check(id, "hud capacity", want.capacity, &got.capacity.get());
    check(id, "hud reserve", want.reserve, &got.reserve.get());
    check(
        id,
        "hud reserve_automatic",
        want.reserve_automatic,
        &(got.reserve_mode == ReserveMode::Automatic),
    );
    check(
        id,
        "hud missiles",
        want.missiles,
        &[missiles.current, missiles.maximum],
    );
    check(
        id,
        "hud position",
        want.position,
        &[got.position.x.0, got.position.y.0],
    );
    check(id, "hud room", want.room.clone(), &got.room.0);
}

fn light(level: u8) -> BlackoutLight {
    if level == BLANK {
        BlackoutLight::ForcedBlank
    } else {
        BlackoutLight::Lit(BlackoutLevel::new(level).expect("a lit level"))
    }
}

const fn level(light: BlackoutLight) -> u8 {
    match light {
        BlackoutLight::ForcedBlank => BLANK,
        BlackoutLight::Lit(level) => level.get(),
    }
}

fn route(name: Option<&str>) -> FlightRoute {
    match name {
        None | Some("ZebesFlight") => FlightRoute::ZebesFlight,
        Some(other) => panic!("unknown target {other}"),
    }
}

fn phase(before: &Snapshot) -> BlackoutPhase {
    let carried = route(before.target.as_deref());
    match before.phase.as_deref().unwrap_or("Shaft") {
        "Shaft" => BlackoutPhase::Shaft,
        "Hold" => BlackoutPhase::Hold(
            WaitPasses::new(before.hold.expect("a wait")).expect("a wait of 1 to 60"),
        ),
        "Fade" => BlackoutPhase::Fade,
        "AwaitBlank" => BlackoutPhase::AwaitBlank,
        "Saving" => BlackoutPhase::Saving(carried),
        "Explosion" => BlackoutPhase::Explosion(carried),
        "Dispatched" => BlackoutPhase::Dispatched(carried),
        other => panic!("unknown phase {other}"),
    }
}

const fn phase_name(phase: BlackoutPhase) -> &'static str {
    match phase {
        BlackoutPhase::Shaft => "Shaft",
        BlackoutPhase::Hold(_) => "Hold",
        BlackoutPhase::Fade => "Fade",
        BlackoutPhase::AwaitBlank => "AwaitBlank",
        BlackoutPhase::Saving(_) => "Saving",
        BlackoutPhase::Explosion(_) => "Explosion",
        BlackoutPhase::Dispatched(_) => "Dispatched",
    }
}

fn sprites(pieces: &[u16]) -> Vec<TimerSprite> {
    pieces.iter().copied().map(TimerSprite).collect()
}

fn pieces(sprites: &[TimerSprite]) -> Vec<u16> {
    sprites.iter().map(|sprite| sprite.0).collect()
}

/// The pass a fixture stands in: the pieces it states, or the suspended phases' pending
/// picture (every suspension follows room work), or a finished pass.
fn pass(before: &Snapshot, phase: BlackoutPhase) -> WorkPass {
    let prepared = || {
        WorkPass::Prepared(PreparedPicture {
            timer_sprites: sprites(before.pending_timer_pieces.as_deref().unwrap_or(&[])),
        })
    };
    if before.pending_timer_pieces.is_some() {
        return prepared();
    }
    match phase {
        BlackoutPhase::AwaitBlank | BlackoutPhase::Saving(_) => prepared(),
        BlackoutPhase::Explosion(_) if !before.final_room_published.unwrap_or(false) => prepared(),
        BlackoutPhase::Shaft
        | BlackoutPhase::Hold(_)
        | BlackoutPhase::Fade
        | BlackoutPhase::Explosion(_)
        | BlackoutPhase::Dispatched(_) => WorkPass::Finished,
    }
}

fn state(before: &Snapshot) -> BlackoutState {
    let phase = phase(before);
    let lit = before.light.unwrap_or(BlackoutLevel::FULL.get());
    BlackoutState {
        phase,
        light: light(lit),
        published: PublishedPicture {
            light: light(before.published_light.unwrap_or(lit)),
            timer_sprites: sprites(before.displayed_timer_pieces.as_deref().unwrap_or(&[])),
            colours: palette(before.colours.as_deref().unwrap_or(INVENTED_COLOURS)),
        },
        pass: pass(before, phase),
        timer: BlackoutTimer {
            time: TimerCentiseconds(before.timer.unwrap_or(INVENTED_TIME)),
            activity: if before.timer_visible.unwrap_or(true) {
                TimerActivity::Active
            } else {
                TimerActivity::Retired
            },
        },
        shaft: if before.shaft_rotates.unwrap_or(true) {
            ShaftStage::Rotating
        } else {
            ShaftStage::Cleared
        },
        finished: FinishedPasses(before.finished.unwrap_or(0)),
        status_bar_frames: StatusBarFrames(before.hud_count.unwrap_or(0)),
    }
}

/// The vectors' name for a request, or none for those the vectors count apart: an ordinary
/// room pass and the cartridge's finished write.
const fn request_name(request: &Request) -> Option<&'static str> {
    Some(match request {
        Request::RoomPass(RoomPass {
            work: RoomWork::Ordinary,
            ..
        })
        | Request::FinishSaveWrite => return None,
        Request::RoomPass(RoomPass {
            work: RoomWork::Locked(_),
            ..
        }) => "ContinueRoom",
        Request::StandAndLock => "StandAndLock",
        Request::DisableShaftInterrupts => "DisableShaftInterrupts",
        Request::PrepareSpriteOnly => "PrepareSpriteOnly",
        Request::CaptureEscapeSave(_) => "CaptureEscapeSave",
        Request::StopMusic(_) => "StopMusic",
        Request::Silence(SoundChannel::One) => "SilenceOne",
        Request::Silence(SoundChannel::Two) => "SilenceTwo",
        Request::Silence(SoundChannel::Three) => "SilenceThree",
        Request::PrepareStationExplosion(_) => "PrepareStationExplosion",
        Request::DispatchExplosion(_) => "DispatchExplosion",
    })
}

fn surroundings(before: &Snapshot, input: Option<Input>) -> Surroundings {
    let reach = match input {
        Some(Input {
            reached: true,
            drawn_timer,
        }) => Reach::Reached(TimerCentiseconds(drawn_timer)),
        _ => Reach::NotReached,
    };
    Surroundings {
        reach,
        timer_sprites: Vec::new(),
        health: Health {
            energy: energy(before.energy.unwrap_or(INVENTED_ENERGY)),
            capacity: energy(before.capacity.unwrap_or(INVENTED_ENERGY)),
        },
        ordinary_hud: ordinary_hud(before.ordinary.as_ref()),
        language: match before.language.as_deref() {
            None | Some("English") => Language::English,
            Some("Japanese") => Language::Japanese,
            Some(other) => panic!("unknown language {other}"),
        },
    }
}

/// The State saved as text and read back, as a restored game would.
fn restored(state: &BlackoutState) -> BlackoutState {
    let saved = toml::to_string(state).expect("the State saves");
    toml::from_str(&saved).expect("the State restores")
}

fn run(vector: &Vector) -> (BlackoutState, Vec<Request>) {
    let mut state = state(&vector.before);
    let mut requests = Vec::new();
    for take in &vector.takes {
        let cut = match take {
            Take::Begin => Cut::Begin(surroundings(&vector.before, vector.input)),
            Take::Publish => Cut::Published(Box::new(palette(PUBLISHED_COLOURS))),
            Take::Interrupt => Cut::Continue,
            Take::VblankEnded => Cut::VerticalIntervalEnded,
            Take::SaveFinished => Cut::SaveCompleted,
            Take::Restore => {
                state = restored(&state);
                continue;
            }
        };
        requests.extend(advance(&mut state, cut));
    }
    (state, requests)
}

fn check<T: PartialEq + core::fmt::Debug>(id: &str, field: &str, want: Option<T>, got: &T) {
    if let Some(want) = want {
        assert_eq!(got, &want, "{id}: {field}");
    }
}

const fn sprite_name(sprite: PassSprite) -> &'static str {
    match sprite {
        PassSprite::Countdown => "Timer",
        PassSprite::StandingPicture => "Body",
    }
}

/// The fields read of the last room pass: its clock, its sprites and the locked bar it drew.
fn check_last_pass(id: &str, after: &Snapshot, requests: &[Request]) {
    let passes: Vec<&RoomPass> = requests
        .iter()
        .filter_map(|request| {
            if let Request::RoomPass(pass) = request {
                Some(pass)
            } else {
                None
            }
        })
        .collect();
    let sum = |count: fn(&RoomPass) -> u8| -> u32 {
        passes.iter().map(|pass| u32::from(count(pass))).sum()
    };
    check(
        id,
        "random_draws",
        after.random_draws,
        &sum(|p| p.random_draws),
    );
    check(
        id,
        "play_frames",
        after.play_frames,
        &sum(|p| p.play_frames),
    );
    let Some(last) = passes.last() else {
        assert!(
            after.clock.is_none() && after.hud_drawn.is_none(),
            "{id}: no room pass"
        );
        return;
    };
    let clock = match last.countdown() {
        CountdownRuns::Counts => "Counting",
        CountdownRuns::OnlyShows => "Frozen",
    };
    check(id, "clock", after.clock.as_deref(), &clock);
    let order: Vec<String> = last
        .sprites
        .iter()
        .map(|s| sprite_name(*s).to_owned())
        .collect();
    check(id, "sprite_order", after.sprite_order.clone(), &order);
    let bar = match &last.work {
        RoomWork::Locked(bar) => Some(bar),
        RoomWork::Ordinary => None,
    };
    check(id, "hud_drawn", after.hud_drawn, &bar.is_some());
    let Some(bar) = bar else { return };
    check(
        id,
        "hud_held",
        after.hud_held,
        &(bar.mover == Mover::StationElevator),
    );
    check(id, "hud_energy", after.hud_energy, &bar.energy.get());
    check(id, "hud_frame", after.hud_frame, &bar.frame.0);
    check(id, "hud_finished", after.hud_finished, &bar.finished.0);
    let events: Vec<String> = bar.events.iter().map(|e| format!("{e:?}")).collect();
    check(id, "hud_events", after.hud_events.clone(), &events);
    if let Some(want) = &after.hud_carried {
        check_ordinary(id, want, &bar.ordinary);
    }
}

fn check_carried(id: &str, want: &Carried, got: Option<&CarriedRun>) {
    let got = got.unwrap_or_else(|| panic!("{id}: no dispatch"));
    check(id, "carried finished", want.finished, &got.finished.0);
    check(id, "carried energy", want.energy, &got.health.energy.get());
    check(
        id,
        "carried capacity",
        want.capacity,
        &got.health.capacity.get(),
    );
    check(
        id,
        "carried subtitles",
        want.subtitles.clone(),
        &format!("{:?}", got.subtitles),
    );
    check(
        id,
        "carried destination",
        want.destination.clone(),
        &format!("{:?}", got.destination),
    );
    check(
        id,
        "carried sprites",
        want.sprites.clone(),
        &pieces(&got.sprites),
    );
    check(
        id,
        "carried colours",
        want.colours.as_deref().map(palette),
        &got.colours,
    );
}

fn check_vector(vector: &Vector) {
    let (state, requests) = run(vector);
    let after = &vector.after;
    let id = vector.id.as_str();
    let hold = match state.phase {
        BlackoutPhase::Hold(wait) => wait.get(),
        BlackoutPhase::Shaft
        | BlackoutPhase::Fade
        | BlackoutPhase::AwaitBlank
        | BlackoutPhase::Saving(_)
        | BlackoutPhase::Explosion(_)
        | BlackoutPhase::Dispatched(_) => 0,
    };
    let target = match state.phase {
        BlackoutPhase::Saving(route)
        | BlackoutPhase::Explosion(route)
        | BlackoutPhase::Dispatched(route) => Some(format!("{route:?}")),
        BlackoutPhase::Shaft
        | BlackoutPhase::Hold(_)
        | BlackoutPhase::Fade
        | BlackoutPhase::AwaitBlank => None,
    };
    let pending = match &state.pass {
        WorkPass::Prepared(picture) => pieces(&picture.timer_sprites),
        WorkPass::Finished => Vec::new(),
    };
    let names: Vec<&str> = requests.iter().filter_map(request_name).collect();
    let room_work = names.iter().filter(|name| **name == "ContinueRoom").count();
    let events: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let save_completions = requests
        .iter()
        .filter(|request| **request == Request::FinishSaveWrite)
        .count();
    let carried = requests.iter().find_map(|request| {
        if let Request::DispatchExplosion(run) = request {
            Some(run.as_ref())
        } else {
            None
        }
    });
    check(
        id,
        "phase",
        after.phase.as_deref(),
        &phase_name(state.phase),
    );
    check(id, "hold", after.hold, &hold);
    check(id, "timer", after.timer, &state.timer.time.0);
    check(id, "light", after.light, &level(state.light));
    check(
        id,
        "published_light",
        after.published_light,
        &level(state.published.light),
    );
    check(id, "finished", after.finished, &state.finished.0);
    check(id, "hud_count", after.hud_count, &state.status_bar_frames.0);
    check(id, "room_work", after.room_work, &room_work);
    check(
        id,
        "save_completions",
        after.save_completions,
        &save_completions,
    );
    check(id, "target", after.target.clone().map(Some), &target);
    check(
        id,
        "timer_visible",
        after.timer_visible,
        &(state.timer.activity == TimerActivity::Active),
    );
    check(
        id,
        "shaft_rotates",
        after.shaft_rotates,
        &(state.shaft == ShaftStage::Rotating),
    );
    check(
        id,
        "final_room_published",
        after.final_room_published,
        &(state.pass == WorkPass::Finished),
    );
    check(
        id,
        "pending_timer_pieces",
        after.pending_timer_pieces.clone(),
        &pending,
    );
    check(
        id,
        "displayed_timer_pieces",
        after.displayed_timer_pieces.clone(),
        &pieces(&state.published.timer_sprites),
    );
    check(id, "events", after.events.clone(), &events);
    check_last_pass(id, after, &requests);
    if let Some(want) = &after.carried {
        check_carried(id, want, carried);
    }
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-blackout").unwrap())
        .expect("the vector file reads")
        .vector
}

fn entry(name: &str) -> BehaviourId {
    BehaviourId::ALL
        .iter()
        .copied()
        .find(|id| format!("{id:?}") == name)
        .unwrap_or_else(|| panic!("unknown entry {name}"))
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    for vector in &vectors {
        assert!(!vector.source.is_empty(), "{}: source", vector.id);
        check_vector(vector);
    }
}

#[test]
fn every_entry_checked_by_vectors_has_one() {
    let vectors = vectors();
    for &id in BehaviourId::ALL {
        let named = vectors
            .iter()
            .any(|vector| vector.entries.iter().any(|name| entry(name) == id));
        let by_vectors = behaviour(id).checked == Checked::ByVectors;
        assert_eq!(named, by_vectors, "{id:?}");
    }
}

#[test]
fn the_catalogue_names_each_entry_once() {
    for &id in BehaviourId::ALL {
        assert_eq!(behaviour(id).id, id);
    }
    let names: Vec<String> = BehaviourId::ALL
        .iter()
        .map(|id| format!("{id:?}"))
        .collect();
    let spec = [
        "CutsMakeWork",
        "LockedRoomPass",
        "LockedStatusBar",
        "ElevatorStopsSamus",
        "PlatformWait",
        "DepartureHandoff",
    ];
    for name in spec {
        assert_eq!(names.iter().filter(|n| *n == name).count(), 1, "{name}");
    }
    assert_eq!(names.len(), spec.len());
}
