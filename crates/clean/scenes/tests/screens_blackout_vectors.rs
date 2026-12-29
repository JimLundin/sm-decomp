#![cfg(test)]

use core::num::Wrapping;

use enum_map::EnumMap;
use render::light::{Level, ScreenLight};
use render::{Colour, PALETTE_SLOTS, Palette};
use scenes::blackout::{
    BlackoutCut, BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, CarriedOwners,
    CountdownRuns, Counts, DepartureHandoff, ElevatorEntry, ElevatorReach, FinishedPasses,
    FlightRoute, Health, HudEvent, LockedStatusBar, Mover, OrdinaryHudInputs, PassSprite,
    PreparedPicture, Reach, Request, RoomGrant, RoomName, RoomOpportunity, RoomPass,
    RoomPassResult, RoomWork, ShaftStage, StatusBarFrames, StatusBarStock, Surroundings,
    TimerActivity, TimerCentiseconds, TimerSprite, WaitPasses, WorkPass, advance, offer,
};
use scenes::zebes::content::SubtitleChoice;
use serde::Deserialize;
use sound::{CueId, EffectOccasion, EffectOffer, MusicAdmission, MusicChange, MusicRequest};
use types::options::Language;
use types::save_files::ExploredCells;
use types::supplies::{Ammo, Reserve, ReserveMode, Stock, Supplies};
use types::{Facing, NamedStart, Pair, WholeEnergy};

const INVENTED_TIME: u32 = 4_321;
const INVENTED_ENERGY: u16 = 99;
const PUBLISHED_COLOURS: Colour = Colour::new(1).unwrap();
const BLANK: u8 = 0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Snapshot,
    takes: vector_file::NonEmpty<Take>,
    input: Option<Input>,
    after: Snapshot,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum RoomPublication {
    Prepared,
    Published,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum RoomHud {
    Ordinary,
    Locked,
    PlayerLocked,
    ElevatorLocked,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Admission {
    Refused,
    WithoutRefusal,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    phase: Option<Phase>,
    hold: Option<u8>,
    timer: Option<u32>,
    light: Option<u8>,
    published_light: Option<u8>,
    finished: Option<u16>,
    room_work: Option<usize>,
    target: Option<FlightRoute>,
    timer_activity: Option<TimerActivity>,
    shaft: Option<ShaftStage>,
    publication: Option<RoomPublication>,
    pending_timer_pieces: Option<Vec<u16>>,
    displayed_timer_pieces: Option<Vec<u16>>,
    events: Option<Vec<Event>>,
    hud_count: Option<u8>,
    energy: Option<u16>,
    supplies: Option<SupplyFields>,
    language: Option<Language>,
    colours: Option<Colour>,
    ordinary: Option<Ordinary>,
    random_draws: Option<u32>,
    play_frames: Option<u32>,
    save_completions: Option<usize>,
    clock: Option<CountdownRuns>,
    sprite_order: Option<Vec<PassSprite>>,
    hud: Option<RoomHud>,
    hud_energy: Option<u16>,
    hud_frame: Option<u8>,
    hud_finished: Option<u16>,
    hud_carried: Option<Ordinary>,
    hud_supplies: Option<SupplyFields>,
    hud_events: Option<Vec<HudEvent>>,
    carried: Option<Carried>,
    admission: Option<Admission>,
    offer_count: Option<usize>,
    completed_count: Option<usize>,
    entry_count: Option<usize>,
    observed_requests: Option<Vec<Event>>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields)]
struct Ordinary {
    position: Option<[u16; 2]>,
    room: Option<RoomName>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SupplyFields {
    capacity: Option<u16>,
    reserve: Option<u16>,
    reserve_capacity: Option<u16>,
    reserve_mode: Option<ReserveMode>,
    missiles: Option<[u16; 2]>,
    super_missiles: Option<[u16; 2]>,
    power_bombs: Option<[u16; 2]>,
}

impl SupplyFields {
    const fn ammunition(&self, ammo: Ammo) -> Option<[u16; 2]> {
        match ammo {
            Ammo::Missiles => self.missiles,
            Ammo::SuperMissiles => self.super_missiles,
            Ammo::PowerBombs => self.power_bombs,
        }
    }

    fn supplies(&self) -> Supplies {
        Supplies {
            energy_capacity: energy(self.capacity.unwrap_or(INVENTED_ENERGY)),
            reserve: Reserve {
                energy: energy(self.reserve.unwrap_or(0)),
                capacity: energy(self.reserve_capacity.unwrap_or(0)),
                mode: self.reserve_mode.unwrap_or(ReserveMode::Manual),
            },
            ammunition: EnumMap::from_fn(|ammo| {
                let [count, capacity] = self.ammunition(ammo).unwrap_or_default();
                Stock { count, capacity }
            }),
        }
    }

    fn check(&self, id: &str, got: &Supplies) {
        check(
            id,
            "hud capacity",
            self.capacity,
            &got.energy_capacity.get(),
        );
        check(id, "hud reserve", self.reserve, &got.reserve.energy.get());
        check(
            id,
            "hud reserve capacity",
            self.reserve_capacity,
            &got.reserve.capacity.get(),
        );
        check(id, "hud reserve_mode", self.reserve_mode, &got.reserve.mode);
        for (ammo, stock) in &got.ammunition {
            check(
                id,
                &format!("hud {ammo:?}"),
                self.ammunition(ammo),
                &[stock.count, stock.capacity],
            );
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Carried {
    finished: Option<u16>,
    subtitles: Option<SubtitleChoice>,
    destination: Option<NamedStart>,
    sprites: Option<Vec<u16>>,
    colours: Option<Colour>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Input {
    reach: Option<ShaftReach>,
    drawn_timer: Option<u32>,
    accepted_hold: Option<u8>,
    prepared_timer_pieces: Option<Vec<u16>>,
    published_colours: Option<Colour>,
}

#[derive(Deserialize, Clone, Copy)]
enum ShaftReach {
    BeforePlatform,
    AtPlatform,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Take {
    Begin,
    Publish,
    Interrupt,
    VblankEnded,
    SaveFinished,
    Restore,
    Admit,
    Offer,
    Complete,
}

fn energy(count: u16) -> WholeEnergy {
    WholeEnergy::new(count).expect("a whole-energy count")
}

const fn palette(colour: Colour) -> Palette {
    Palette([colour; PALETTE_SLOTS])
}

fn room_name(name: Option<RoomName>) -> RoomName {
    let Some(room) = name else {
        return RoomName("Invented".to_owned());
    };
    room
}

fn ordinary_hud(ordinary: Option<&Ordinary>) -> OrdinaryHudInputs {
    let given = ordinary.cloned().unwrap_or_default();
    let [x, y] = given.position.unwrap_or_default();
    OrdinaryHudInputs {
        stock: StatusBarStock(0),
        facing: Facing::Right,
        position: Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        },
        room: room_name(given.room),
        map: ExploredCells::zeroed(),
        mini_map_turn: hud::MiniMapTurn::Held,
        mini_map_power: hud::MiniMapPower::On,
    }
}

fn check_ordinary(id: &str, want: &Ordinary, got: &OrdinaryHudInputs) {
    let Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    } = got.position;
    check(id, "hud position", want.position, &[x, y]);
    check(id, "hud room", want.room.clone(), &got.room);
}

fn light(level: u8) -> ScreenLight {
    if level == BLANK {
        ScreenLight::BLACK
    } else {
        ScreenLight::Lit(Level::new(level).expect("a lit level"))
    }
}

fn level(shown: ScreenLight) -> u8 {
    let level = shown.level().get();
    assert_eq!(shown, light(level), "blank at 0 or lit from 1");
    level
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Shaft,
    Hold,
    Fade,
    AwaitBlank,
    Saving,
    Explosion,
    Dispatched,
}

fn phase(before: &Snapshot) -> BlackoutPhase {
    let carried = before.target.unwrap_or(FlightRoute::ZebesFlight);
    match before.phase.unwrap_or(Phase::Shaft) {
        Phase::Shaft => BlackoutPhase::Shaft,
        Phase::Hold => BlackoutPhase::Hold(
            WaitPasses::new(before.hold.expect("a wait")).expect("a wait of 1 to 60"),
        ),
        Phase::Fade => BlackoutPhase::Fade,
        Phase::AwaitBlank => BlackoutPhase::AwaitBlank,
        Phase::Saving => BlackoutPhase::Saving(carried),
        Phase::Explosion => BlackoutPhase::Explosion(carried),
        Phase::Dispatched => BlackoutPhase::Dispatched(carried),
    }
}

const fn phase_name(phase: BlackoutPhase) -> Phase {
    match phase {
        BlackoutPhase::Shaft => Phase::Shaft,
        BlackoutPhase::Hold(_) => Phase::Hold,
        BlackoutPhase::Fade => Phase::Fade,
        BlackoutPhase::AwaitBlank => Phase::AwaitBlank,
        BlackoutPhase::Saving(_) => Phase::Saving,
        BlackoutPhase::Explosion(_) => Phase::Explosion,
        BlackoutPhase::Dispatched(_) => Phase::Dispatched,
    }
}

fn sprites(pieces: &[u16]) -> Vec<TimerSprite> {
    pieces.iter().copied().map(TimerSprite).collect()
}

fn pieces(sprites: &[TimerSprite]) -> Vec<u16> {
    sprites.iter().map(|&TimerSprite(sprite)| sprite).collect()
}

fn pass(before: &Snapshot, phase: BlackoutPhase) -> WorkPass {
    match (
        before.pending_timer_pieces.as_deref(),
        phase,
        before.publication,
    ) {
        (Some(pieces), _, _) => WorkPass::Prepared(PreparedPicture {
            timer_sprites: sprites(pieces),
        }),
        (None, BlackoutPhase::AwaitBlank | BlackoutPhase::Saving(_), _)
        | (None, BlackoutPhase::Explosion(_), None | Some(RoomPublication::Prepared)) => {
            WorkPass::Prepared(PreparedPicture {
                timer_sprites: Vec::new(),
            })
        }
        (
            None,
            BlackoutPhase::Shaft
            | BlackoutPhase::Hold(_)
            | BlackoutPhase::Fade
            | BlackoutPhase::Dispatched(_),
            _,
        )
        | (None, BlackoutPhase::Explosion(_), Some(RoomPublication::Published)) => {
            WorkPass::Finished
        }
    }
}

fn state(before: &Snapshot) -> BlackoutState {
    let phase = phase(before);
    let lit = match before.light {
        Some(light) => light,
        None => Level::FULL.get(),
    };
    BlackoutState {
        phase,
        light: light(lit),
        published: BlackoutPicture {
            light: light(before.published_light.unwrap_or(lit)),
            timer_sprites: sprites(match before.displayed_timer_pieces.as_deref() {
                Some(pieces) => pieces,
                None => &[],
            }),
        },
        pass: pass(before, phase),
        timer: BlackoutTimer {
            time: TimerCentiseconds(before.timer.unwrap_or(INVENTED_TIME)),
            activity: before.timer_activity.unwrap_or(TimerActivity::Active),
        },
        shaft: before.shaft.unwrap_or(ShaftStage::Rotating),
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    RoomPass,
    ContinueRoom,
    StandAndLock,
    DisableShaftInterrupts,
    PrepareSpriteOnly,
    CaptureEscapeSave,
    StopMusic,
    Music,
    SilenceOne,
    SilenceTwo,
    SilenceThree,
    UnexpectedEffect,
    PrepareStationExplosion,
    DispatchExplosion,
}

const fn request_name(request: &Request) -> Option<Event> {
    match request {
        Request::RoomPass(RoomPass {
            work: RoomWork::Ordinary,
            ..
        })
        | Request::FinishSaveWrite => None,
        Request::RoomPass(RoomPass {
            work: RoomWork::Locked(_),
            ..
        }) => Some(Event::ContinueRoom),
        Request::StandAndLock => Some(Event::StandAndLock),
        Request::DisableShaftInterrupts => Some(Event::DisableShaftInterrupts),
        Request::PrepareSpriteOnly => Some(Event::PrepareSpriteOnly),
        Request::CaptureEscapeSave(_) => Some(Event::CaptureEscapeSave),
        Request::Music(MusicRequest {
            change: MusicChange::Silence,
            delay,
            admission: MusicAdmission::DropAtSeven,
        }) if delay.get() == 8 => Some(Event::StopMusic),
        Request::Music(_) => Some(Event::Music),
        Request::Effect(EffectOffer {
            cue: CueId::SamusSilence,
            occasion: EffectOccasion::Usual,
        }) => Some(Event::SilenceOne),
        Request::Effect(EffectOffer {
            cue: CueId::BackgroundSilence,
            occasion: EffectOccasion::Usual,
        }) => Some(Event::SilenceTwo),
        Request::Effect(EffectOffer {
            cue: CueId::ContactSilence,
            occasion: EffectOccasion::Blackout,
        }) => Some(Event::SilenceThree),
        Request::Effect(_) => Some(Event::UnexpectedEffect),
        Request::PrepareStationExplosion(_) => Some(Event::PrepareStationExplosion),
        Request::DispatchExplosion(_) => Some(Event::DispatchExplosion),
    }
}

fn owners(before: &Snapshot) -> CarriedOwners {
    let unstated_supplies = SupplyFields::default();
    CarriedOwners {
        health: Health {
            energy: energy(before.energy.unwrap_or(INVENTED_ENERGY)),
        },
        supplies: before
            .supplies
            .as_ref()
            .unwrap_or(&unstated_supplies)
            .supplies(),
        ordinary_hud: ordinary_hud(before.ordinary.as_ref()),
        language: before.language.unwrap_or_default(),
    }
}

fn countdown(input: &Input) -> TimerCentiseconds {
    TimerCentiseconds(
        input
            .drawn_timer
            .expect("a reach names the countdown it drew"),
    )
}

fn scoped_reach(input: &Input) -> ElevatorReach {
    ElevatorReach {
        hold: ElevatorReach::FULL_HOLD,
        countdown: countdown(input),
    }
}

fn reported_reach(input: &Input) -> ElevatorReach {
    ElevatorReach {
        hold: input
            .accepted_hold
            .expect("an admission names the reported hold"),
        countdown: countdown(input),
    }
}

fn prepared(input: &Input) -> PreparedPicture {
    PreparedPicture {
        timer_sprites: sprites(match input.prepared_timer_pieces.as_deref() {
            Some(pieces) => pieces,
            None => &[],
        }),
    }
}

fn result(input: &Input) -> RoomPassResult {
    RoomPassResult {
        reach: match input.reach {
            Some(ShaftReach::AtPlatform) => Reach::Reached(scoped_reach(input)),
            None | Some(ShaftReach::BeforePlatform) => Reach::NotReached,
        },
        picture: prepared(input),
    }
}

fn entry(state: &BlackoutState, input: &Input) -> ElevatorEntry {
    ElevatorEntry {
        reach: reported_reach(input),
        picture: prepared(input),
        light: state.light,
        published: state.published.clone(),
    }
}

fn restored(state: &BlackoutState) -> BlackoutState {
    let saved = toml::to_string(state).expect("the State saves");
    let restored = toml::from_str(&saved).expect("the State restores");
    assert_eq!(state, &restored);
    restored
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Exchange {
    Granted,
    Completed,
    Admitted,
    Refused,
}

struct Run {
    state: BlackoutState,
    colours: Palette,
    carried_colours: Option<Palette>,
    counts: Counts,
    requests: Vec<Request>,
    exchanges: Vec<Exchange>,
}

impl Run {
    fn round_tripped(self) -> Self {
        Self {
            state: restored(&self.state),
            counts: toml::from_str(&toml::to_string(&self.counts).unwrap()).unwrap(),
            colours: self.colours,
            carried_colours: self.carried_colours,
            requests: self.requests,
            exchanges: self.exchanges,
        }
    }

    fn take(&mut self, requests: Vec<Request>) {
        self.exchanges.extend(
            requests
                .iter()
                .filter(|&request| request == &Request::StandAndLock)
                .map(|_| Exchange::Admitted),
        );
        if requests
            .iter()
            .any(|request| matches!(request, Request::DispatchExplosion(_)))
        {
            self.carried_colours = Some(self.colours.clone());
        }
        self.requests.extend(requests);
    }

    fn offer(&mut self, owners: CarriedOwners, completion: Option<RoomPassResult>) {
        match offer(&mut self.state, self.counts, owners) {
            RoomOpportunity::Pass(grant) => self.granted(grant, completion),
            RoomOpportunity::Dispatched(handoff) => {
                self.take(Vec::from([Request::DispatchExplosion(handoff)]));
            }
            RoomOpportunity::Withheld => {
                assert_eq!(completion, None, "nothing to complete");
            }
        }
    }

    fn granted(&mut self, grant: RoomGrant, completion: Option<RoomPassResult>) {
        self.exchanges.push(Exchange::Granted);
        self.requests.push(Request::RoomPass(grant.pass().clone()));
        if let Some(result) = completion {
            self.exchanges.push(Exchange::Completed);
            let requests = grant.complete(&mut self.state, result);
            self.take(requests);
        }
    }

    fn admit(&mut self, input: &Input) {
        match entry(&self.state, input).admit() {
            Ok(admitted) => {
                self.state = admitted;
                self.exchanges.push(Exchange::Admitted);
            }
            Err(refused) => {
                assert_eq!(
                    refused.entry,
                    entry(&self.state, input),
                    "a refused entry comes back whole"
                );
                self.exchanges.push(Exchange::Refused);
            }
        }
    }

    fn cut(&mut self, cut: BlackoutCut, published_colours: Colour) {
        let finished = self.counts.finished;
        let requests = advance(&mut self.state, &mut self.counts, cut);
        if self.counts.finished != finished {
            self.colours = palette(published_colours);
        }
        self.take(requests);
    }

    fn count(&self, exchange: Exchange) -> usize {
        self.exchanges
            .iter()
            .filter(|&seen| seen == &exchange)
            .count()
    }
}

fn initial_run(before: &Snapshot) -> Run {
    Run {
        state: state(before),
        counts: Counts {
            finished: FinishedPasses(before.finished.unwrap_or(0)),
            status_bar_frames: StatusBarFrames(before.hud_count.unwrap_or(0)),
        },
        colours: palette(before.colours.unwrap_or(Colour::BLACK)),
        carried_colours: None,
        requests: Vec::new(),
        exchanges: Vec::new(),
    }
}

fn saved_cut(take: Take, id: &str) -> BlackoutCut {
    assert_eq!(
        take,
        Take::SaveFinished,
        "{id}: a completion without its offer"
    );
    BlackoutCut::SaveCompleted
}

fn run(vector: &Vector) -> Run {
    let unstated = Input::default();
    let input = vector.input.as_ref().unwrap_or(&unstated);
    let mut run = initial_run(&vector.before);
    let colours = input.published_colours.unwrap_or(PUBLISHED_COLOURS);
    let mut takes = vector.takes.iter().peekable();
    while let Some(take) = takes.next() {
        match take {
            Take::Begin => run.cut(
                BlackoutCut::Begin(Surroundings {
                    owners: owners(&vector.before),
                    result: result(input),
                }),
                colours,
            ),
            Take::Publish => run.cut(BlackoutCut::Published, colours),
            Take::Interrupt => run.cut(BlackoutCut::Continue, colours),
            Take::VblankEnded => run.cut(BlackoutCut::VerticalIntervalEnded, colours),
            &other @ (Take::SaveFinished | Take::Complete) => {
                run.cut(saved_cut(other, &vector.id), colours);
            }
            Take::Restore => run = run.round_tripped(),
            Take::Admit => run.admit(input),
            Take::Offer => {
                let completion = takes.next_if_eq(&&Take::Complete).map(|_| result(input));
                run.offer(owners(&vector.before), completion);
            }
        }
    }
    run
}

fn check<T: PartialEq + core::fmt::Debug>(id: &str, field: &str, want: Option<T>, got: &T) {
    if let Some(wanted) = want {
        assert_eq!(got, &wanted, "{id}: {field}");
    }
}

fn room_pass(request: &Request) -> Option<&RoomPass> {
    match request {
        Request::RoomPass(pass) => Some(pass),
        Request::StandAndLock
        | Request::DisableShaftInterrupts
        | Request::PrepareSpriteOnly
        | Request::CaptureEscapeSave(_)
        | Request::FinishSaveWrite
        | Request::Music(_)
        | Request::Effect(_)
        | Request::PrepareStationExplosion(_)
        | Request::DispatchExplosion(_) => None,
    }
}

fn dispatched_explosion(request: &Request) -> Option<&DepartureHandoff> {
    let Request::DispatchExplosion(explosion) = request else {
        return None;
    };
    Some(explosion.as_ref())
}

fn check_last_pass(id: &str, after: &Snapshot, requests: &[Request]) {
    let mut passes = requests.iter().filter_map(room_pass);
    check(
        id,
        "random_draws",
        after.random_draws,
        &passes
            .clone()
            .map(|pass| u32::from(pass.random_draws))
            .sum(),
    );
    check(
        id,
        "play_frames",
        after.play_frames,
        &passes.clone().map(|pass| u32::from(pass.play_frames)).sum(),
    );
    match passes.next_back() {
        Some(last) => check_pass(id, after, last),
        None => {
            assert_eq!(after.clock, None, "{id}: no room pass");
            assert_eq!(after.hud, None, "{id}: no room pass");
        }
    }
}

fn check_pass(id: &str, after: &Snapshot, last: &RoomPass) {
    check(id, "clock", after.clock, &last.countdown());
    check(
        id,
        "sprite_order",
        after.sprite_order.as_deref(),
        &last.sprites.as_slice(),
    );
    let bar = match &last.work {
        RoomWork::Locked(bar) => Some(bar),
        RoomWork::Ordinary => None,
    };
    if let Some(wanted) = after.hud {
        assert_eq!(wanted, room_hud(wanted, bar), "{id}: hud");
    }
    if let Some(status) = bar {
        check_bar(id, after, status);
    }
}

const fn room_hud(wanted: RoomHud, bar: Option<&LockedStatusBar>) -> RoomHud {
    match (wanted, bar) {
        (_, None) => RoomHud::Ordinary,
        (RoomHud::Locked, Some(_)) => RoomHud::Locked,
        (_, Some(status)) => match status.mover {
            Mover::Player => RoomHud::PlayerLocked,
            Mover::StationElevator => RoomHud::ElevatorLocked,
        },
    }
}

fn check_bar(id: &str, after: &Snapshot, status: &LockedStatusBar) {
    check(id, "hud_energy", after.hud_energy, &status.energy.get());
    let StatusBarFrames(hud_frame) = status.frame;
    check(id, "hud_frame", after.hud_frame, &hud_frame);
    let FinishedPasses(hud_finished) = status.finished;
    check(id, "hud_finished", after.hud_finished, &hud_finished);
    check(id, "hud_events", after.hud_events.as_ref(), &&status.events);
    if let Some(want) = &after.hud_carried {
        check_ordinary(id, want, &status.ordinary);
    }
    if let Some(want) = &after.hud_supplies {
        want.check(id, &status.supplies);
    }
}

fn check_carried(
    id: &str,
    want: &Carried,
    got: Option<&DepartureHandoff>,
    colours: Option<&Palette>,
) {
    assert_ne!(got, None, "{id}: no dispatch");
    check_received(id, want, got.expect("a dispatch"), colours);
}

fn check_received(
    id: &str,
    want: &Carried,
    received: &DepartureHandoff,
    colours: Option<&Palette>,
) {
    let FinishedPasses(finished) = received.finished;
    check(id, "carried finished", want.finished, &finished);
    check(id, "carried subtitles", want.subtitles, &received.subtitles);
    check(
        id,
        "carried destination",
        want.destination,
        &received.destination,
    );
    check(
        id,
        "carried sprites",
        want.sprites.clone(),
        &pieces(&received.sprites),
    );
    check(
        id,
        "carried colours",
        want.colours.map(|colour| Some(palette(colour))),
        &colours.cloned(),
    );
}

fn observed_name(request: &Request) -> Option<Event> {
    match request {
        Request::RoomPass(_) => Some(Event::RoomPass),
        other @ (Request::StandAndLock
        | Request::DisableShaftInterrupts
        | Request::PrepareSpriteOnly
        | Request::CaptureEscapeSave(_)
        | Request::FinishSaveWrite
        | Request::Music(_)
        | Request::Effect(_)
        | Request::PrepareStationExplosion(_)
        | Request::DispatchExplosion(_)) => request_name(other),
    }
}

fn check_vector(vector: &Vector) {
    assert_ne!(vector.source.len(), 0, "{}: source", vector.id);
    let run = run(vector);
    let state = &run.state;
    let requests = run.requests.as_slice();
    let after = &vector.after;
    let id = vector.id.as_str();
    let events: Vec<Event> = requests.iter().filter_map(request_name).collect();
    let room_work = events
        .iter()
        .filter(|&event| event == &Event::ContinueRoom)
        .count();
    let save_completions = requests
        .iter()
        .filter(|&request| request == &Request::FinishSaveWrite)
        .count();
    let carried = requests.iter().find_map(dispatched_explosion);
    check_phase(id, after, state);
    let FinishedPasses(finished) = run.counts.finished;
    check(id, "finished", after.finished, &finished);
    let StatusBarFrames(hud_count) = run.counts.status_bar_frames;
    check(id, "hud_count", after.hud_count, &hud_count);
    check(id, "room_work", after.room_work, &room_work);
    check(
        id,
        "save_completions",
        after.save_completions,
        &save_completions,
    );
    check_route(id, after, state);
    check(id, "events", after.events.clone(), &events);
    check_pictures(id, after, state, &run.colours);
    check_exchange(id, after, &run);
    check_last_pass(id, after, requests);
    if let Some(want) = &after.carried {
        check_carried(id, want, carried, run.carried_colours.as_ref());
    }
}

fn check_phase(id: &str, after: &Snapshot, state: &BlackoutState) {
    check(id, "phase", after.phase, &phase_name(state.phase));
    check(id, "hold", after.hold, &hold_of(state.phase));
    let TimerCentiseconds(time) = state.timer.time;
    check(id, "timer", after.timer, &time);
    check(id, "light", after.light, &level(state.light));
    check(
        id,
        "published_light",
        after.published_light,
        &level(state.published.light),
    );
}

fn check_route(id: &str, after: &Snapshot, state: &BlackoutState) {
    check(
        id,
        "target",
        after.target.map(Some),
        &target_of(state.phase),
    );
    check(
        id,
        "timer_activity",
        after.timer_activity,
        &state.timer.activity,
    );
    check(id, "shaft", after.shaft, &state.shaft);
}

fn hold_of(phase: BlackoutPhase) -> u8 {
    match phase {
        BlackoutPhase::Hold(wait) => wait.get(),
        BlackoutPhase::Shaft
        | BlackoutPhase::Fade
        | BlackoutPhase::AwaitBlank
        | BlackoutPhase::Saving(_)
        | BlackoutPhase::Explosion(_)
        | BlackoutPhase::Dispatched(_) => 0,
    }
}

const fn target_of(phase: BlackoutPhase) -> Option<FlightRoute> {
    match phase {
        BlackoutPhase::Saving(route)
        | BlackoutPhase::Explosion(route)
        | BlackoutPhase::Dispatched(route) => Some(route),
        BlackoutPhase::Shaft
        | BlackoutPhase::Hold(_)
        | BlackoutPhase::Fade
        | BlackoutPhase::AwaitBlank => None,
    }
}

fn check_pictures(id: &str, after: &Snapshot, state: &BlackoutState, colours: &Palette) {
    let pending = match &state.pass {
        WorkPass::Prepared(picture) => pieces(&picture.timer_sprites),
        WorkPass::Finished => Vec::new(),
    };
    let publication = match &state.pass {
        WorkPass::Prepared(_) => RoomPublication::Prepared,
        WorkPass::Finished => RoomPublication::Published,
    };
    check(id, "publication", after.publication, &publication);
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
    check(id, "colours", after.colours.map(palette), colours);
}

fn check_exchange(id: &str, after: &Snapshot, run: &Run) {
    let observed: Vec<Event> = run.requests.iter().filter_map(observed_name).collect();
    check(
        id,
        "observed_requests",
        after.observed_requests.clone(),
        &observed,
    );
    check(
        id,
        "offer_count",
        after.offer_count,
        &run.count(Exchange::Granted),
    );
    check(
        id,
        "completed_count",
        after.completed_count,
        &run.count(Exchange::Completed),
    );
    check(
        id,
        "entry_count",
        after.entry_count,
        &run.count(Exchange::Admitted),
    );
    let admission = if run.exchanges.contains(&Exchange::Refused) {
        Admission::Refused
    } else {
        Admission::WithoutRefusal
    };
    check(id, "admission", after.admission, &admission);
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-blackout").expect("the vector file reads")
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let _ = vector_file::for_each_case(&vectors, check_vector)
        .expect("the vector suite contains cases");
}
