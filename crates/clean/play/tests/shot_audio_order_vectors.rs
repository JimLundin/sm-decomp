#![cfg(test)]

use core::num::Wrapping;
use enum_map::EnumMap;
use play::{
    OrdinarySoundOffers, PadHold, PassageRoomSound, PassageSoundAppearance, RoomLock,
    RoomPlayerAdmission, RoomSound, RoomSoundRefusal, RoomSoundReport, RoomSoundService, ShotOwner,
    ShotWork, ShotWorkReport, passage_jump_history,
};
use player::State;
use player::appearance::{
    AppearanceContent, AppearanceProgram, Branch, ButtonHold, Charge, Clip, ClipMarks,
    ClipProgress, Control, Figure, Frames, Hold, Pace, Paces, PassageSpinRefusal, PulseColours,
    Step,
};
use player::pose::{Action, Sprite};
use projectiles::{Event, ShotSlot};
use render::{PALETTE_SLOTS, Palettes};
use rooms::doors::{
    ColourGroup, ContentsProgress, Door, Doors, EscapeContext, Exports, FadeTime, Finishing,
    FrameOfPlay, HerSound, Inputs, ItemVisibility, Passage, PassagePublication,
    PassageSoundPermission, PassageSounds, PassageTimer, PassageWork, Phase, Report, RoomMusic,
    Rules, Scene,
};
use serde::Deserialize;
use session::modes::WorkStart;
use sound::{
    CueAllowance, CueId, EffectBank, EffectBankRow, EffectDisposition, EffectOccasion, EffectOffer,
    EffectOfferResult, EffectRefusal, EffectSender, EffectService, MusicHeard, MusicReply,
    MusicWaiting, OfferCurrent, PopulationSoundOffers, Request, SoundGroup, Sounds,
};
use types::{DoorwayId, Facing, Pair, WholeEnergy, ZERO, program};

mod clip_inputs;
mod sound_motion;

mod room_order;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    shot_work: vector_file::NonEmpty<ShotVector>,
    room_sound_work: vector_file::NonEmpty<RoomSoundVector>,
    room_offer_order: vector_file::NonEmpty<RoomOrderVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Source {
    #[serde(rename = "recorded")]
    Recorded,
    #[serde(rename = "constructed")]
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Refused {
    Update,
    Draw,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShotVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u32>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "actor_consumed_shot")]
    _actor_consumed_shot: Option<ActorShot>,
    #[serde(rename = "flying_picture")]
    _flying_picture: Option<FlyingPicture>,
    #[serde(default)]
    contacts: Vec<u8>,
    draw: Option<ShotDraw>,
    refusal: Option<Refused>,
    #[serde(default)]
    visits: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomSoundVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cuts")]
    _cuts: Option<Vec<u32>>,
    #[serde(rename = "permission_restored")]
    _permission_restored: Option<u32>,
    #[serde(rename = "first_presentation")]
    _first_presentation: Option<u32>,
    permission_before: Option<Sounds>,
    cue: Option<RoomCue>,
    release: Option<SoundRelease>,
    service: Option<SoundService>,
    offer_admitted: Option<OfferAdmission>,
    permission_after: Option<Sounds>,
    #[serde(rename = "visits")]
    _visits: Option<Vec<String>>,
}

#[derive(Deserialize)]
enum ActorShot {
    Consumed,
}

#[derive(Deserialize)]
enum FlyingPicture {
    Visible,
    Absent,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum ShotDraw {
    Requested,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum RoomCue {
    Quiet,
    Burst,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum SoundRelease {
    LetThrough,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
enum SoundService {
    Service,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum OfferAdmission {
    Admitted,
    Refused,
}

impl OfferAdmission {
    const fn of(result: EffectDisposition) -> Self {
        match result {
            EffectDisposition::Joined => Self::Admitted,
            EffectDisposition::AtLimit
            | EffectDisposition::Disabled
            | EffectDisposition::Demo
            | EffectDisposition::Explosion => Self::Refused,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct ActorOffer {
    _actor: u16,
    cue: CueId,
    moment: ActorMoment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
struct ServiceWrite {
    group: SoundGroup,
    write: Request,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum PassageCut {
    FirstQuieting,
    LastBrightening,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum ActorMoment {
    ActorTurn,
    ActorPicture,
    LateRoom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum StrideMark {
    #[default]
    Unmarked,
    Marked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum ActorPicture {
    #[default]
    Kept,
    Discarded,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum RoomEnergy {
    #[default]
    Usual,
    Low,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum PlayerPicture {
    #[default]
    Other,
    EndOfSpin,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum ItemChange {
    #[default]
    Unchanged,
    Changed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum PlayerWork {
    #[default]
    Running,
    Held,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
enum HurtPalette {
    #[default]
    Inactive,
    Active,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Boost {
    marked_stride: StrideMark,
    first_holds: [u8; 5],
    laps: [u8; 5],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomOrderVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    source: Source,
    #[serde(rename = "row")]
    _row: Option<String>,
    #[serde(rename = "cut")]
    _cut: Option<u16>,
    service: RoomSoundService,
    room: Option<PassageCut>,
    permission_before: Option<Sounds>,
    permission_after: Option<Sounds>,
    continued_from: Option<String>,
    #[serde(default)]
    before: std::collections::BTreeMap<SoundGroup, sound::CueQueue>,
    #[serde(default)]
    before_lines: std::collections::BTreeMap<SoundGroup, CueId>,
    #[serde(default)]
    before_progress: std::collections::BTreeMap<SoundGroup, sound::SenderProgress>,
    #[serde(default)]
    actor_turn: Vec<EffectOffer>,
    #[serde(default)]
    actor_offers: Vec<ActorOffer>,
    #[serde(default)]
    late_room: Vec<EffectOffer>,
    cry_at_picture: Option<ActorMoment>,
    #[serde(default)]
    discard_picture: ActorPicture,
    touchdown: Option<CueId>,
    doorway_sound: Option<CueId>,
    held_spin: Option<CueId>,
    boost: Option<Boost>,
    first_hold: Option<u8>,
    laps_left: Option<u8>,
    #[serde(default)]
    low_energy: RoomEnergy,
    #[serde(default)]
    player_picture: PlayerPicture,
    #[serde(default)]
    changed_item: ItemChange,
    #[serde(default)]
    player_held: PlayerWork,
    #[serde(default)]
    hurt_palette: HurtPalette,
    #[serde(default)]
    offers: Vec<sound::EffectOfferResult>,
    #[serde(default)]
    writes: Vec<ServiceWrite>,
    refusal: Option<EffectRefusal>,
    #[serde(default)]
    after: std::collections::BTreeMap<SoundGroup, sound::CueQueue>,
    #[serde(default)]
    after_lines: std::collections::BTreeMap<SoundGroup, CueId>,
    #[serde(default)]
    after_progress: std::collections::BTreeMap<SoundGroup, sound::SenderProgress>,
}

fn vectors() -> VectorFile {
    let text = vector_file::read("shot-audio-order").expect("expected the shot and sound vectors");
    toml::from_str(&text).expect("expected the vectors to parse")
}

const UPDATE_EVENTS: [Event; 3] = [
    Event::PendingAimConsumed,
    Event::FireSound {
        slot: ShotSlot::Slot1,
        offer: EffectOffer::usual(CueId::Beam),
    },
    Event::ImpactSound {
        slot: ShotSlot::Slot0,
        offer: EffectOffer::usual(CueId::BeamImpact),
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AdmittedContact {
    index: u8,
    consumes: Option<ShotSlot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ContactReceipt {
    index: u8,
    consumed: Option<ShotSlot>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Drawing {
    after: Vec<ShotSlot>,
}

struct Owner {
    refusal: Option<Refused>,
    visits: Vec<String>,
    consumed: Vec<ShotSlot>,
}

impl ShotOwner for Owner {
    type Contact = AdmittedContact;
    type ContactReceipt = ContactReceipt;
    type Draw = ShotDraw;
    type DrawOutput = Drawing;
    type Refusal = Refused;

    fn update(&mut self) -> Result<Vec<Event>, Refused> {
        self.visits.push("Update".to_owned());
        match self.refusal {
            Some(Refused::Update) => Err(Refused::Update),
            Some(Refused::Draw) | None => Ok(Vec::from(UPDATE_EVENTS)),
        }
    }

    fn contact(&mut self, contact: AdmittedContact) -> ContactReceipt {
        self.visits.push(format!("Contact{}", contact.index));
        self.consumed.extend(contact.consumes);
        ContactReceipt {
            index: contact.index,
            consumed: contact.consumes,
        }
    }

    fn draw(&mut self, _: ShotDraw) -> Result<Drawing, Refused> {
        self.visits.push("Draw".to_owned());
        match self.refusal {
            Some(Refused::Draw) => Err(Refused::Draw),
            Some(Refused::Update) | None => Ok(Drawing {
                after: self.consumed.clone(),
            }),
        }
    }
}

fn consumes(index: u8) -> Option<ShotSlot> {
    if index == 0 {
        Some(ShotSlot::Slot0)
    } else {
        None
    }
}

struct ShotRun {
    owner: Owner,
    result: Result<ShotWorkReport<ContactReceipt, Drawing>, Refused>,
}

fn run_shot(contacts: &[u8], draw: Option<ShotDraw>, refusal: Option<Refused>) -> ShotRun {
    let mut owner = Owner {
        refusal,
        visits: Vec::new(),
        consumed: Vec::new(),
    };
    let work = ShotWork {
        contacts: contacts.iter().map(|&index| AdmittedContact {
            index,
            consumes: consumes(index),
        }),
        draw,
    };
    let result = work.run(&mut owner);
    ShotRun { owner, result }
}

#[test]
fn each_constructed_shot_visits_update_contacts_in_order_then_draw() {
    let file = vectors();
    for row in file
        .shot_work
        .iter()
        .filter(|row| row.source == Source::Constructed)
    {
        let id = &row.id;
        let ShotRun { owner, result } = run_shot(&row.contacts, row.draw, row.refusal);
        assert_eq!(owner.visits, row.visits, "{id}: visits");
        assert_eq!(result.as_ref().err().copied(), row.refusal, "{id}: refusal");
        if let Ok(report) = result {
            assert_eq!(report.events, UPDATE_EVENTS, "{id}: ordered update events");
            let receipts: Vec<ContactReceipt> = row
                .contacts
                .iter()
                .map(|&index| ContactReceipt {
                    index,
                    consumed: consumes(index),
                })
                .collect();
            assert_eq!(report.contacts, receipts, "{id}: contact receipts in order");
            let drawing = row.draw.map(|ShotDraw::Requested| Drawing {
                after: owner.consumed,
            });
            assert_eq!(report.drawing, drawing, "{id}: drawing after the contacts");
        }
    }
}

#[test]
fn a_refused_draw_reaches_the_caller_after_the_contacts() {
    let ShotRun { owner, result } =
        run_shot(&[1, 0], Some(ShotDraw::Requested), Some(Refused::Draw));
    assert_eq!(owner.visits, ["Update", "Contact1", "Contact0", "Draw"]);
    assert_eq!(owner.consumed, [ShotSlot::Slot0]);
    assert_eq!(result.err(), Some(Refused::Draw));
}

const SHAFT: EffectOffer = EffectOffer::usual(CueId::ShaftExplosion);
const SILENCE: EffectOffer = EffectOffer::usual(CueId::BackgroundSilence);
const SAMUS_SILENCE: EffectOffer = EffectOffer::usual(CueId::SamusSilence);
const STOP_SPIN: EffectOffer = EffectOffer::usual(CueId::SpinEnded);
const RESTART: EffectOffer =
    EffectOffer::new(CueId::ScrewAttack, EffectOccasion::PassageSpinRestart);

const LEADING_BANK_ROWS: [EffectBankRow; 4] = [
    EffectBankRow::new(
        CueId::BackgroundSilence,
        SoundGroup::Ambient,
        EffectOccasion::Usual,
        CueAllowance::Fifteen,
    ),
    EffectBankRow::new(
        CueId::ShaftExplosion,
        SoundGroup::Ambient,
        EffectOccasion::Usual,
        CueAllowance::Six,
    ),
    EffectBankRow::new(
        CueId::SamusSilence,
        SoundGroup::Action,
        EffectOccasion::Usual,
        CueAllowance::Fifteen,
    ),
    EffectBankRow::new(
        CueId::SpinEnded,
        SoundGroup::Action,
        EffectOccasion::Usual,
        CueAllowance::Fifteen,
    ),
];

fn effect_bank(restart_occasion: EffectOccasion) -> EffectBank {
    EffectBank::new(&Vec::from_iter(LEADING_BANK_ROWS.into_iter().chain([
        EffectBankRow::new(
            CueId::ScrewAttack,
            SoundGroup::Action,
            restart_occasion,
            CueAllowance::Nine,
        ),
        EffectBankRow::new(
            CueId::Door,
            SoundGroup::Contact,
            EffectOccasion::Usual,
            CueAllowance::One,
        ),
    ])))
    .unwrap()
}

fn sender_before(bank: &EffectBank, row: &RoomSoundVector) -> EffectSender {
    let mut sender = EffectSender::new(
        bank,
        OfferCurrent {
            sounds: row.permission_before.unwrap_or(Sounds::Enabled),
            ..OfferCurrent::ENABLED
        },
    );
    if row.service == Some(SoundService::Service) {
        let _ = sender.offer(SHAFT).unwrap();
    }
    sender
}

fn rooms_report(row: &RoomSoundVector) -> Report {
    let base = Report::play();
    let sound_permission = if row.release == Some(SoundRelease::LetThrough) {
        Some(PassageSoundPermission::Release)
    } else {
        base.sound_permission
    };
    Report {
        sound_permission,
        ..base
    }
}

const AMBIENT_SERVICE: RoomSoundService = RoomSoundService::Ambient(Request::Absent);
const NO_SERVICE: RoomSoundService = RoomSoundService::All(EffectService::Withheld);

fn send_crossing<A: AppearanceContent>(
    sender: &EffectSender,
    room: &Report,
    appearance: Option<PassageSoundAppearance<'_, A>>,
    sound: PassageRoomSound,
) -> Result<RoomSoundReport, RoomSoundRefusal> {
    sound.run(sender.clone(), room, appearance)
}

fn crossing_sound(offers: &[EffectOffer], service: RoomSoundService) -> PassageRoomSound {
    PassageRoomSound {
        actors: PopulationSoundOffers {
            turns: offers.to_vec(),
            ..PopulationSoundOffers::default()
        },
        drawing: None,
        service,
    }
}

#[test]
fn each_constructed_room_sound_turn_goes_to_the_carried_sender() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    for row in vectors()
        .room_sound_work
        .iter()
        .filter(|row| row.source == Source::Constructed)
    {
        let id = &row.id;
        let sender = sender_before(&bank, row);
        let queued_before = sender.waiting(CueId::ShaftExplosion).unwrap().get();
        let offers = crossing_offers(row);
        let room = rooms_report(row);
        let service = crossing_service(row);
        let RoomSoundReport {
            sender: next_sender,
            offers: reports,
            ..
        } = send_crossing::<WallJump>(&sender, &room, None, crossing_sound(offers, service))
            .unwrap();
        assert_eq!(reports.len(), offers.len(), "{id}: offers generated");
        if let Some(admitted) = row.offer_admitted {
            assert_eq!(
                OfferAdmission::of(reports.first().unwrap().result),
                admitted,
                "{id}: offer admitted"
            );
        }
        if let Some(after) = row.permission_after {
            assert_eq!(
                next_sender.state().current.sounds,
                after,
                "{id}: permission"
            );
        }
        if row.service == Some(SoundService::Service) {
            assert_served_once(id, &next_sender, queued_before);
        }
    }
}

fn crossing_offers(row: &RoomSoundVector) -> &[EffectOffer] {
    if row.cue == Some(RoomCue::Burst) {
        &[SHAFT]
    } else {
        &[]
    }
}

fn crossing_service(row: &RoomSoundVector) -> RoomSoundService {
    if row.service == Some(SoundService::Service) {
        AMBIENT_SERVICE
    } else {
        NO_SERVICE
    }
}

fn assert_served_once(id: &str, sender: &EffectSender, queued_before: u8) {
    assert_eq!(
        sender.state().request_lines[SoundGroup::Ambient],
        Request::Cue(CueId::ShaftExplosion),
        "{id}: served"
    );
    assert_eq!(
        sender.waiting(CueId::ShaftExplosion).unwrap().get(),
        queued_before.checked_sub(1).unwrap(),
        "{id}: served once"
    );
}

#[test]
fn the_recorded_hall_hold_and_shaft_release_reach_the_sender() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let held = held_wall_jump();
    let content = WallJump::admitted(held.figure);
    for row in vectors()
        .room_sound_work
        .iter()
        .filter(|row| row.source == Source::Recorded)
    {
        let room = recorded_room(&row.id);
        let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
        let report = send_crossing(
            &sender,
            &room,
            Some(content.passage_appearance(&held)),
            crossing_sound(&[SHAFT], NO_SERVICE),
        )
        .unwrap();
        let shaft = report.offers.last().unwrap();
        assert_eq!(shaft.cue, CueId::ShaftExplosion);
        assert_eq!(
            OfferAdmission::of(shaft.result),
            row.offer_admitted.unwrap()
        );
    }
}

fn recorded_room(id: &str) -> Report {
    match id {
        "R-hall-silent" => {
            passage_cut(
                Doors::Passing(passage()),
                PassageWork::Ready,
                PassageSounds::Pending,
            )
            .report
        }
        other => {
            assert_eq!(
                other, "R-shaft-audible",
                "unrecognized recorded room vector {other}"
            );
            Report::play()
        }
    }
}

struct WallJump {
    figure: Figure,
    clip: Clip,
    paces: Paces,
}

const WALL_SCREW_START: Step = Step(3);

impl WallJump {
    fn passage_appearance(&self, held: &State) -> PassageSoundAppearance<'_, Self> {
        PassageSoundAppearance {
            figure: held.figure,
            progress: held.appearance.animation.progress,
            content: self,
            shoot_held: ButtonHold::Held,
            charge: Charge::new(Charge::QUIET_BELOW).unwrap(),
        }
    }

    fn admitted(figure: Figure) -> Self {
        let shown = AppearanceProgram::show(Hold::new(1).unwrap(), None);
        let branch = Branch {
            spin: Step::FIRST,
            space_jump: Step(2),
            screw_attack: WALL_SCREW_START,
        };
        let clip = Clip::new(
            program::Program(Vec::from([
                shown.clone(),
                program::Step::Family(Control::Branch(branch)),
                shown.clone(),
                shown,
                program::Step::Family(Control::Again(WALL_SCREW_START)),
            ])),
            ClipMarks::default(),
        );
        let paces = Paces {
            plain: Pace(Vec::new()),
            boosted: EnumMap::from_array([
                Pace(Vec::new()),
                Pace(Vec::new()),
                Pace(Vec::new()),
                Pace(Vec::new()),
                Pace(Vec::new()),
            ]),
        };
        assert_eq!(
            clip.admission(figure, &paces),
            Ok(()),
            "expected an admitted wall-jump clip for {figure:?}"
        );
        Self {
            figure,
            clip,
            paces,
        }
    }
}

impl AppearanceContent for WallJump {
    fn clip(&self, figure: &Figure) -> Option<&Clip> {
        if figure == &self.figure {
            Some(&self.clip)
        } else {
            None
        }
    }

    fn paces(&self) -> &Paces {
        &self.paces
    }

    fn pulse_colours(&self) -> &PulseColours {
        panic!("the passage sound visit has no palette input");
    }
}

fn held_wall_jump() -> State {
    let base = State::appears(Pair { x: ZERO, y: ZERO }, Facing::Right, WholeEnergy::ZERO);
    let Figure { pose: before, .. } = base.figure;
    let pose = player::pose::Pose {
        action: Action::WallJumping,
        ..before
    };
    let movement = base.movement;
    let appearance = base.appearance;
    let animation = appearance
        .animation
        .with_progress(ClipProgress::new(WALL_SCREW_START, Frames::NONE));
    State {
        figure: Figure {
            pose,
            sprite: Sprite::Plain,
        },
        movement: player::movement::Samus { pose, ..movement },
        appearance: player::appearance::Appearance {
            animation,
            ..appearance
        },
        ..base
    }
}

fn passage() -> Passage {
    Passage::through(Door {
        doorway: DoorwayId(1),
        items_dark: ItemVisibility::Visible,
    })
}

fn passage_cut(doors: Doors, turn_ready: PassageWork, sounds_sent: PassageSounds) -> Exports {
    step_passage_cut(
        doors,
        turn_ready,
        sounds_sent,
        PassagePublication::Publishes,
    )
}

fn quiet_scene() -> Scene {
    Scene {
        her: Pair { x: ZERO, y: ZERO },
        seen: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
        camera: Pair { x: ZERO, y: ZERO },
        palettes: Palettes::BLACK,
    }
}

fn step_passage_cut(
    doors: Doors,
    turn_ready: PassageWork,
    sounds_sent: PassageSounds,
    publishes: PassagePublication,
) -> Exports {
    let scene = quiet_scene();
    let rules = Rules::default();
    let inputs = Inputs {
        play: FrameOfPlay {
            reached: &[],
            door_cells: &[],
            here_dark: ItemVisibility::Visible,
        },
        turn_ready,
        publishes,
        sounds_sent,
        timer_running: PassageTimer::Dormant,
        doorway: None,
        groups: [ColourGroup::Other; PALETTE_SLOTS],
        music_reply: &MusicReply {
            waiting: MusicWaiting::Ready,
            set: None,
            track: MusicHeard::Silence,
        },
        room_music: &RoomMusic {
            set: None,
            track: None,
        },
        contents: ContentsProgress::BeforeSet,
        escape: EscapeContext::NoEscape,
    };
    doors.step(scene, &inputs, &rules)
}

fn final_brightening() -> Doors {
    let last = u16::from(Rules::default().fade_steps).saturating_add(2);
    Doors::Passing(Passage {
        phase: Phase::Brightening(FadeTime(last)),
        ..passage()
    })
}

#[derive(Debug, PartialEq, Eq)]
struct Offered {
    offer: EffectOffer,
    disposition: EffectDisposition,
}

impl Offered {
    const fn joined(offer: EffectOffer) -> Self {
        Self {
            offer,
            disposition: EffectDisposition::Joined,
        }
    }

    const fn disabled(offer: EffectOffer) -> Self {
        Self {
            offer,
            disposition: EffectDisposition::Disabled,
        }
    }
}

fn named(results: &[EffectOfferResult]) -> Vec<Offered> {
    results
        .iter()
        .map(|report| Offered {
            offer: EffectOffer::new(report.cue, report.occasion),
            disposition: report.result,
        })
        .collect()
}

fn held_after_spin() -> State {
    let base = State::appears(Pair { x: ZERO, y: ZERO }, Facing::Right, WholeEnergy::ZERO);
    let appearance = base.appearance;
    State {
        appearance: player::appearance::Appearance {
            kept_action: Action::Spinning,
            ..appearance
        },
        ..base
    }
}

fn ordinary_held_offers(
    sender: EffectSender,
    admission: RoomPlayerAdmission,
    player: &State,
) -> RoomSoundReport {
    RoomSound::new(sender)
        .finish(
            None,
            &[],
            OrdinarySoundOffers {
                warning: None,
                held_drawing: admission.held_drawing(player),
                late_population: None,
                service: NO_SERVICE,
            },
        )
        .unwrap()
}

#[test]
fn ordinary_held_drawing_reuses_retained_action_until_locked_preparation() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let mut held = held_after_spin();
    let start = held.clone();
    let pad_hold = RoomPlayerAdmission {
        lock: RoomLock::Open,
        pad: PadHold::Holding,
    };
    pad_hold.prepare_held(&mut held);
    let first = ordinary_held_offers(sender, pad_hold, &held);
    let repeated = ordinary_held_offers(first.sender, pad_hold, &held);
    assert_eq!(named(&first.offers), [Offered::joined(STOP_SPIN)]);
    assert_eq!(named(&repeated.offers), named(&first.offers));
    assert_eq!(held, start);

    let open = RoomPlayerAdmission {
        pad: PadHold::Released,
        ..pad_hold
    };
    assert_eq!(open.held_drawing(&held), None);

    let locked = RoomPlayerAdmission {
        lock: RoomLock::Locked,
        ..open
    };
    locked.prepare_held(&mut held);
    let prepared = ordinary_held_offers(repeated.sender, locked, &held);
    assert_eq!(prepared.offers, []);
    assert_eq!(held.appearance.kept_action, Action::Still);
    assert_eq!(held.appearance.animation, start.appearance.animation);
    assert_eq!(held.movement, start.movement);
    assert_eq!(held.last_draw_jump, start.last_draw_jump);
}

#[test]
fn quieting_gives_held_drawing_the_new_permission() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let held = held_after_spin();
    let content = WallJump::admitted(held.figure);
    let start = Doors::Passing(passage());
    let quieting = passage_cut(start.clone(), PassageWork::Ready, PassageSounds::Pending);
    let visit = passage_jump_history(&start, WorkStart::Began, &quieting.report);
    let report = PassageRoomSound {
        actors: PopulationSoundOffers::default(),
        drawing: visit.drawing_sound(&held),
        service: NO_SERVICE,
    }
    .run(
        sender,
        &quieting.report,
        Some(PassageSoundAppearance {
            shoot_held: ButtonHold::Released,
            charge: Charge::new(0).unwrap(),
            ..content.passage_appearance(&held)
        }),
    )
    .unwrap();
    assert_eq!(
        named(&report.offers),
        [
            Offered::joined(SAMUS_SILENCE),
            Offered::joined(SILENCE),
            Offered::disabled(STOP_SPIN),
        ]
    );
}

fn overrun_draw(start: &Doors, held: &State, sender: EffectSender) -> EffectSender {
    let content = WallJump::admitted(held.figure);
    let pending = step_passage_cut(
        start.clone(),
        PassageWork::Pending,
        PassageSounds::Sent,
        PassagePublication::Held,
    );
    assert_eq!(pending.report.finishing, Finishing::Overrun);
    let visit = passage_jump_history(start, WorkStart::Began, &pending.report);
    let draw = PassageRoomSound {
        actors: PopulationSoundOffers {
            turns: Vec::from([SHAFT]),
            ..PopulationSoundOffers::default()
        },
        drawing: visit.drawing_sound(held),
        service: NO_SERVICE,
    }
    .run(
        sender,
        &pending.report,
        Some(content.passage_appearance(held)),
    )
    .unwrap();
    assert_eq!(
        named(&draw.offers),
        [Offered::disabled(SHAFT), Offered::disabled(STOP_SPIN)],
    );
    assert_eq!(draw.sender.state().current.sounds, Sounds::Disabled);
    draw.sender
}

fn quiet_release(start: &Doors, held: &State, sender: EffectSender) -> EffectSender {
    let content = WallJump::admitted(held.figure);
    let release = passage_cut(start.clone(), PassageWork::Ready, PassageSounds::Sent);
    assert_eq!(*release.doors(), Doors::Play);
    let resumed_visit = passage_jump_history(start, WorkStart::Continues, &release.report);
    let released = PassageRoomSound {
        actors: PopulationSoundOffers::default(),
        drawing: resumed_visit.drawing_sound(held),
        service: NO_SERVICE,
    }
    .run(
        sender,
        &release.report,
        Some(content.passage_appearance(held)),
    )
    .unwrap();
    assert_eq!(released.offers, []);
    assert_eq!(released.sender.state().current.sounds, Sounds::Enabled);
    released.sender
}

#[test]
fn last_brightening_draws_on_the_overrun_and_keeps_the_release_continuation_quiet() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(
        &bank,
        OfferCurrent {
            sounds: Sounds::Disabled,
            ..OfferCurrent::ENABLED
        },
    );
    let held = held_after_spin();
    let start = final_brightening();
    let drawn = overrun_draw(&start, &held, sender);
    let released = quiet_release(&start, &held, drawn);
    let later = ordinary_held_offers(
        released,
        RoomPlayerAdmission {
            lock: RoomLock::Open,
            pad: PadHold::Holding,
        },
        &held,
    );
    assert_eq!(named(&later.offers), [Offered::joined(STOP_SPIN)]);
}

#[test]
fn passage_orders_the_doorway_hold_release_restart_and_later_shaft_offer() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let held = held_wall_jump();
    let progress = held.appearance.animation.progress;
    assert_eq!(progress.step(), WALL_SCREW_START);
    assert_eq!(progress.time_left(), Frames::NONE);

    let entry = quieting_entry(&sender, &held);
    assert_waiting_quiet(&entry, &held);

    let saved = toml::to_string(entry.sender.state()).unwrap();
    let checkpoint = toml::from_str(&saved).unwrap();
    let restored_sender = EffectSender::restore(&bank, checkpoint).unwrap();
    assert_eq!(restored_sender.state().current.sounds, Sounds::Disabled);

    let pending = pending_quiet(&restored_sender, &held);
    let finished = released_restart(pending, restored_sender, &held);
    assert_shaft_reoffer(&finished);
}

struct PassageStep {
    doors: Doors,
    sender: EffectSender,
}

fn quieting_entry(sender: &EffectSender, held: &State) -> PassageStep {
    let content = WallJump::admitted(held.figure);
    let quieting = passage_cut(
        Doors::Passing(passage()),
        PassageWork::Ready,
        PassageSounds::Pending,
    );
    let entry = send_crossing(
        sender,
        &quieting.report,
        Some(content.passage_appearance(held)),
        crossing_sound(&[SHAFT], NO_SERVICE),
    )
    .unwrap();
    assert_eq!(
        named(&entry.offers),
        [
            Offered::joined(STOP_SPIN),
            Offered::joined(SILENCE),
            Offered::disabled(SHAFT)
        ]
    );
    let entry_sender = entry.sender;
    assert_eq!(entry_sender.state().current.sounds, Sounds::Disabled);
    assert_eq!(
        entry_sender.state().request_lines[SoundGroup::Ambient],
        Request::Absent
    );
    PassageStep {
        doors: quieting.doors().clone(),
        sender: entry_sender,
    }
}

fn assert_waiting_quiet(entry: &PassageStep, held: &State) {
    let content = WallJump::admitted(held.figure);
    let waiting = passage_cut(
        entry.doors.clone(),
        PassageWork::Ready,
        PassageSounds::Pending,
    );
    assert_eq!(waiting.doors(), &entry.doors);
    assert_eq!(
        send_crossing(
            &entry.sender,
            &waiting.report,
            Some(content.passage_appearance(held)),
            crossing_sound(&[], NO_SERVICE)
        )
        .unwrap()
        .offers,
        []
    );
}

fn pending_quiet(sender: &EffectSender, held: &State) -> Doors {
    let content = WallJump::admitted(held.figure);
    let pending = passage_cut(
        final_brightening(),
        PassageWork::Pending,
        PassageSounds::Sent,
    );
    assert_eq!(
        send_crossing(
            sender,
            &pending.report,
            Some(content.passage_appearance(held)),
            crossing_sound(&[], NO_SERVICE)
        )
        .unwrap()
        .offers,
        []
    );
    pending.doors().clone()
}

fn released_restart(pending: Doors, sender: EffectSender, held: &State) -> EffectSender {
    let content = WallJump::admitted(held.figure);
    let release = passage_cut(pending, PassageWork::Ready, PassageSounds::Sent);
    assert_eq!(*release.doors(), Doors::Play);
    let door = EffectOffer::usual(CueId::Door);
    let finished = PassageRoomSound {
        actors: PopulationSoundOffers {
            turns: Vec::from([SHAFT, door]),
            ..PopulationSoundOffers::default()
        },
        drawing: Some(STOP_SPIN),
        service: NO_SERVICE,
    }
    .run(
        sender,
        &release.report,
        Some(content.passage_appearance(held)),
    )
    .unwrap();
    assert_eq!(
        named(&finished.offers),
        [
            Offered::disabled(SHAFT),
            Offered::disabled(door),
            Offered::disabled(STOP_SPIN),
            Offered::joined(RESTART)
        ]
    );
    assert_eq!(finished.sender.state().current.sounds, Sounds::Enabled);
    finished.sender
}

fn assert_shaft_reoffer(sender: &EffectSender) {
    let later = send_crossing::<WallJump>(
        sender,
        &Report::play(),
        None,
        crossing_sound(&[SHAFT], AMBIENT_SERVICE),
    )
    .unwrap();
    assert_eq!(named(&later.offers), [Offered::joined(SHAFT)]);
    let later_sender = later.sender;
    assert_eq!(
        later_sender.state().request_lines[SoundGroup::Ambient],
        Request::Cue(CueId::BackgroundSilence)
    );
    assert_eq!(
        later_sender.waiting(CueId::ShaftExplosion).unwrap().get(),
        1
    );
}

#[test]
fn refused_restart_withholds_the_release_and_earlier_results() {
    let bank = effect_bank(EffectOccasion::Usual);
    let current = OfferCurrent {
        sounds: Sounds::Disabled,
        ..OfferCurrent::ENABLED
    };
    let sender = EffectSender::new(&bank, current);
    let before = sender.state().clone();
    let held = held_wall_jump();
    let content = WallJump::admitted(held.figure);
    let release = passage_cut(final_brightening(), PassageWork::Ready, PassageSounds::Sent);
    assert_eq!(
        send_crossing(
            &sender,
            &release.report,
            Some(content.passage_appearance(&held)),
            crossing_sound(&[SHAFT], AMBIENT_SERVICE)
        ),
        Err(RoomSoundRefusal::Sender(EffectRefusal::UnknownOccasion))
    );
    assert_eq!(sender.state(), &before);
}

#[test]
fn release_refuses_when_the_selected_wall_jump_clip_is_missing() {
    let held = held_wall_jump();
    let held_figure = held.figure;
    let content = WallJump::admitted(Figure {
        sprite: Sprite::OtherSuit,
        ..held_figure
    });
    assert_eq!(
        content.clip(&held.figure),
        None,
        "content.clip(&held.figure) must be None"
    );
    let release = passage_cut(final_brightening(), PassageWork::Ready, PassageSounds::Sent);
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    assert_eq!(
        send_crossing(
            &sender,
            &release.report,
            Some(content.passage_appearance(&held)),
            crossing_sound(&[SHAFT], NO_SERVICE)
        ),
        Err(RoomSoundRefusal::SpinRestart(
            PassageSpinRefusal::UnavailableWallJumpSections
        ))
    );
}

#[test]
fn required_passage_appearance_refuses_when_the_held_player_is_missing() {
    let release = passage_cut(final_brightening(), PassageWork::Ready, PassageSounds::Sent);
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    assert_eq!(
        send_crossing::<WallJump>(
            &sender,
            &release.report,
            None,
            crossing_sound(&[SHAFT], NO_SERVICE)
        ),
        Err(RoomSoundRefusal::MissingAppearance(HerSound::SpinAgain))
    );
}

#[test]
fn a_refused_actor_offer_withholds_quieting_offers_and_hold() {
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    let before = sender.state().clone();
    let held = held_wall_jump();
    let content = WallJump::admitted(held.figure);
    let quieting = passage_cut(
        Doors::Passing(passage()),
        PassageWork::Ready,
        PassageSounds::Pending,
    );
    let actor = EffectOffer::usual(CueId::TailSwish);
    assert_eq!(
        send_crossing(
            &sender,
            &quieting.report,
            Some(content.passage_appearance(&held)),
            crossing_sound(&[actor], NO_SERVICE)
        ),
        Err(RoomSoundRefusal::Sender(EffectRefusal::UnknownCue))
    );
    assert_eq!(sender.state(), &before);
}
