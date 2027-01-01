#![cfg(test)]

use core::num::Wrapping;
use enum_map::EnumMap;
use play::{
    OrdinarySoundOffers, PadHold, PassageRoomSound, PassageSoundAppearance, RoomLock,
    RoomPlayerAdmission, RoomSound, RoomSoundRefusal, RoomSoundReport, RoomSoundService, ShotWork,
    ShotWorkReport, passage_jump_history,
};
use player::State;
use player::appearance::{
    AppearanceContent, AppearanceProgram, Branch, ButtonHold, Charge, Clip, ClipMarks,
    ClipProgress, Control, Figure, FigureClip, Frames, Hold, Pace, Paces, PassageSpinRefusal,
    PulseColours, Step,
};
use player::pose::{Action, Sprite};
use projectiles::{Event, ShotSlot};
use render::{PALETTE_SLOTS, Palettes, RowColours};
use rooms::doors::{
    ColourGroup, ContentsProgress, Door, Doors, EscapeContext, Exports, FadeTime, Finishing,
    FrameOfPlay, Inputs, ItemVisibility, Passage, PassagePublication, PassageSoundPermission,
    PassageSounds, PassageTimer, PassageWork, Phase, Report, RoomMusic, Rules, SamusSound, Scene,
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
    weapon_offer_order: vector_file::NonEmpty<WeaponOrderVector>,
    shot_work: vector_file::NonEmpty<ShotVector>,
    room_sound_work: vector_file::NonEmpty<RoomSoundVector>,
    room_offer_order: vector_file::NonEmpty<RoomOrderVector>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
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
    entries: Vec<String>,
    source: Source,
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
    entries: Vec<String>,
    source: Source,
    permission_before: Option<Sounds>,
    cue: Option<RoomCue>,
    release: Option<SoundRelease>,
    service: Option<SoundService>,
    offer_admitted: Option<OfferAdmission>,
    permission_after: Option<Sounds>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum StrideMark {
    Unmarked,
    Marked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ActorPicture {
    Kept,
    Discarded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum RoomEnergy {
    Usual,
    Low,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlayerPicture {
    Other,
    EndOfSpin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ItemChange {
    Unchanged,
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum PlayerWork {
    Running,
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum HurtPalette {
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
    entries: Vec<String>,
    source: Source,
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
    discard_picture: ActorPicture,
    touchdown: Option<CueId>,
    doorway_sound: Option<CueId>,
    held_spin: Option<CueId>,
    boost: Option<Boost>,
    first_hold: Option<u8>,
    laps_left: Option<u8>,
    low_energy: RoomEnergy,
    player_picture: PlayerPicture,
    changed_item: ItemChange,
    player_held: PlayerWork,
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

impl Owner {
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
    let result = work
        .update(|| owner.update())
        .map(|updated| updated.contact(|contact| owner.contact(contact)))
        .and_then(|contacted| contacted.draw(|drawing| owner.draw(drawing)));
    ShotRun { owner, result }
}

#[test]
fn each_constructed_shot_visits_update_contacts_in_order_then_draw() {
    let file = vectors();
    for row in &file.shot_work {
        assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
    }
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
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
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

fn send_crossing(
    sender: &EffectSender,
    room: &Report,
    appearance: Option<PassageSoundAppearance<'_>>,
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
        } = send_crossing(&sender, &room, None, crossing_sound(offers, service)).unwrap();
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
    clips: [FigureClip; 1],
    paces: Paces,
    pulse_colours: PulseColours,
}

const WALL_SCREW_START: Step = Step(3);

const BLACK_PULSE: PulseColours = PulseColours {
    hurt: RowColours::BLACK,
    suits: EnumMap::from_array([RowColours::BLACK; 3]),
    cinematic_grey: RowColours::BLACK,
};

impl WallJump {
    fn passage_appearance(&self, held: &State) -> PassageSoundAppearance<'_> {
        PassageSoundAppearance {
            figure: held.figure,
            progress: held.appearance.animation.progress,
            content: self.view(),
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
            clips: [FigureClip { figure, clip }],
            paces,
            pulse_colours: BLACK_PULSE,
        }
    }

    const fn view(&self) -> AppearanceContent<'_> {
        AppearanceContent {
            clips: &self.clips,
            paces: &self.paces,
            pulse_colours: &self.pulse_colours,
        }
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
        samus: Pair { x: ZERO, y: ZERO },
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
    let start = held;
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
    assert_eq!(release.doors(), &Doors::Play);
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
    assert_eq!(release.doors(), &Doors::Play);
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
    let later = send_crossing(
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
        content.view().clip(&held.figure),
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
            PassageSpinRefusal::WallJumpsMissing
        ))
    );
}

#[test]
fn required_passage_appearance_refuses_when_the_held_player_is_missing() {
    let release = passage_cut(final_brightening(), PassageWork::Ready, PassageSounds::Sent);
    let bank = effect_bank(EffectOccasion::PassageSpinRestart);
    let sender = EffectSender::new(&bank, OfferCurrent::ENABLED);
    assert_eq!(
        send_crossing(
            &sender,
            &release.report,
            None,
            crossing_sound(&[SHAFT], NO_SERVICE)
        ),
        Err(RoomSoundRefusal::MissingAppearance(SamusSound::SpinAgain))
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

mod weapon_setup;

use collision::{ActorUpdates, ContactFacts, ContactTime, Interactions, ProtectionFrames};
use play::{
    ContactGeometry, OwnerCandidate, PopulationEncounter, PopulationReceipt, PopulationVisit,
    Preparation, PreparationInput, PreparedPopulation, RunningCut, RunningRefusal,
    RunningWeaponCandidates, RunningWeaponRefusal, RunningWeapons, ScheduledTurn, WeaponOffer,
    WeaponVisit,
};
use projectiles::{CannonClock, ShotConsumption, ShotCooldown, ShotState};
use sound::{CueQueue, EffectBatch, SenderCheckpoint, SenderProgress};
use std::collections::BTreeMap;
use std::sync::mpsc;
use types::weapons::{FiringDirection, UpdateMode};
#[derive(Deserialize)]
struct Companion {
    weapon_setup: WeaponSetup,
}
#[derive(Deserialize)]
struct WeaponSetup {
    before: WeaponBefore,
}
#[derive(Deserialize)]
struct WeaponBefore {
    state: weapon_setup::ShotSetup,
    input: weapon_setup::UpdateSetup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Weapon {
    Held,
    ShotsOnly,
    WithCannon,
}
impl Weapon {
    fn offer(self) -> Option<WeaponOffer> {
        let opportunity = match self {
            Self::Held => None,
            Self::ShotsOnly => Some(UpdateMode::ShotsOnly),
            Self::WithCannon => Some(UpdateMode::WithCannon),
        };
        opportunity.map(|mode| WeaponOffer {
            mode,
            clock: CannonClock::Running,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Admission {
    Held,
    Admitted,
}
impl Admission {
    fn player<F>(self, receiver: F) -> ScheduledTurn<F>
    where
        F: FnOnce(&PopulationEncounter, &mut EffectBatch) -> Result<u8, Fault>,
    {
        self.schedule(receiver)
    }

    fn schedule<T>(self, receiver: T) -> ScheduledTurn<T> {
        match self {
            Self::Held => ScheduledTurn::Held,
            Self::Admitted => ScheduledTurn::Admitted(receiver),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Visit {
    Prepare,
    Weapons,
    Population,
    Movement,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Fault {
    Preparation,
    Update,
    FireOccasion,
    ImpactOccasion,
    Population,
    Movement,
    Service,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Reason {
    Preparation,
    Update,
    UnknownOccasion,
    Population,
    Movement,
    WrongQueue,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Service {
    Ordinary,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Mark {
    First,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum WeaponEvent {
    Fire,
    Protect,
    Impact,
    OtherImpact,
    Aim,
    SubstituteFire,
}
fn events(list: &[WeaponEvent]) -> Vec<Event> {
    use ShotSlot::{Slot0, Slot1};
    list.iter()
        .map(|given| match given {
            WeaponEvent::Fire => Event::FireSound {
                slot: Slot0,
                offer: EffectOffer::usual(CueId::Beam),
            },
            WeaponEvent::SubstituteFire => Event::FireSound {
                slot: Slot0,
                offer: EffectOffer::usual(CueId::BeamImpact),
            },
            WeaponEvent::Impact | WeaponEvent::OtherImpact => Event::ImpactSound {
                slot: if *given == WeaponEvent::Impact {
                    Slot0
                } else {
                    Slot1
                },
                offer: EffectOffer::usual(CueId::BeamImpact),
            },
            WeaponEvent::Protect => Event::Protection(ProtectionFrames(10)),
            WeaponEvent::Aim => Event::PendingAimConsumed,
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Refusal {
    inject: Fault,
    reason: Reason,
    visits: Vec<Visit>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Continuation {
    weapon: Weapon,
    population: Admission,
    movement: Admission,
    expected_visits: Vec<Visit>,
    expected_events: Vec<WeaponEvent>,
    offers: Vec<EffectOfferResult>,
    writes: BTreeMap<SoundGroup, CueId>,
    after: BTreeMap<SoundGroup, CueQueue>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponOrderVector {
    id: String,
    entries: Vec<String>,
    source: Source,
    weapon: Weapon,
    population: Admission,
    movement: Admission,
    permission: Sounds,
    before: BTreeMap<SoundGroup, CueQueue>,
    events: Vec<WeaponEvent>,
    actors: Vec<CueId>,
    mark: Option<Mark>,
    expected_mark: Option<ShotConsumption>,
    expected_events: Vec<WeaponEvent>,
    expected_visits: Vec<Visit>,
    offers: Vec<EffectOfferResult>,
    after: BTreeMap<SoundGroup, CueQueue>,
    service: Option<Service>,
    writes: Option<BTreeMap<SoundGroup, CueId>>,
    refusals: Option<Vec<Refusal>>,
    continuation: Option<Continuation>,
}

fn weapon_bank() -> EffectBank {
    use CueAllowance::{Fifteen, Six};
    use CueId::{Beam, BeamImpact, Door, Hurt, Land, ShaftExplosion};
    use SoundGroup::{Action, Ambient, Contact};
    EffectBank::new(&[
        EffectBankRow::new(Beam, Action, EffectOccasion::Usual, Fifteen),
        EffectBankRow::new(BeamImpact, Ambient, EffectOccasion::Usual, Six),
        EffectBankRow::new(Door, Contact, EffectOccasion::Usual, Six),
        EffectBankRow::new(ShaftExplosion, Ambient, EffectOccasion::Usual, Six),
        EffectBankRow::new(Hurt, Action, EffectOccasion::Usual, Six),
        EffectBankRow::new(Land, Contact, EffectOccasion::Usual, Six),
    ])
    .unwrap()
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PreparedRoom {
    sender: EffectSender,
    weapons: RunningWeapons,
    actor: u8,
    movement: u8,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct PublishedTurn {
    room: PreparedRoom,
    events: Vec<Event>,
    offers: Vec<EffectOfferResult>,
    writes: sound::EffectServiceResult,
    receipt: Option<OwnerCandidate<u8, NoDeferred>>,
    player: Option<u8>,
    encounter: PopulationEncounter,
}
struct PreparedTurn<'a> {
    setup: &'a WeaponBefore,
    weapon: Weapon,
    population: Admission,
    movement: Admission,
    events: &'a [WeaponEvent],
    actors: &'a [CueId],
    mark: Option<Mark>,
    service: Option<Service>,
    offers: &'a [EffectOfferResult],
}
fn receipt(actor: u8, cues: &[CueId]) -> PopulationReceipt<u8, NoDeferred> {
    PopulationReceipt {
        owner: OwnerCandidate {
            candidate: actor,
            deferred: NoDeferred,
        },
        encounter: PopulationEncounter::QUIET,
        sounds: PopulationSoundOffers {
            turns: cues.iter().copied().map(EffectOffer::usual).collect(),
            picture: Vec::new(),
            late_room: Vec::new(),
        },
    }
}
fn preparation() -> Preparation {
    Preparation {
        camera: Pair { x: ZERO, y: ZERO },
        facts: ContactFacts {
            actor_updates: ActorUpdates::Enabled,
            interactions: Interactions::Enabled,
            samus_time: ContactTime::Running,
            enemies_time: ContactTime::Running,
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct NoDeferred;
struct PrefixInput<'a> {
    cues: &'a [CueId],
}
const ENTERING_MOVEMENT: u8 = 7;
fn prefix_population(
    offer: play::PopulationOffer,
    input: &mut PrefixInput<'_>,
) -> Result<PopulationReceipt<u8, NoDeferred>, Fault> {
    if offer.contact_geometry() != ContactGeometry::Available {
        return Err(Fault::Population);
    }
    Ok(receipt(0, input.cues))
}
fn prefix_player(encounter: &PopulationEncounter, _: &mut EffectBatch) -> Result<u8, Fault> {
    if *encounter != PopulationEncounter::QUIET {
        return Err(Fault::Movement);
    }
    Ok(ENTERING_MOVEMENT)
}
fn check_discard(room: &PreparedRoom, attempt: &RoomSound, fault: Fault) {
    use CueId::{Beam, BeamImpact, Door};
    let cues: &[CueId] = match fault {
        Fault::Preparation | Fault::Update | Fault::FireOccasion => &[],
        Fault::ImpactOccasion => &[Beam],
        Fault::Population => &[Beam, BeamImpact],
        Fault::Movement | Fault::Service => &[Beam, BeamImpact, Door],
    };
    let mut expected_prefix = RoomSound::new(room.sender.clone());
    let cut = RunningCut {
        population: ScheduledTurn::Admitted(prefix_population),
        player: ScheduledTurn::Admitted(prefix_player),
        start: preparation().camera,
        contact_geometry: ContactGeometry::Available,
    };
    let _ = cut.run(PrefixInput { cues }, &mut expected_prefix).unwrap();
    assert_eq!(attempt, &expected_prefix, "{fault:?}");
}

struct WeaponAttempt<'a> {
    room: &'a PreparedRoom,
    fault: Option<Fault>,
    trace: mpsc::Sender<Visit>,
}
impl WeaponAttempt<'_> {
    fn visit(&self, visit: Visit, fault: Fault) -> Result<(), Fault> {
        self.trace.send(visit).unwrap();
        if self.fault == Some(fault) {
            Err(fault)
        } else {
            Ok(())
        }
    }
    fn update(
        &self,
        shots: &mut projectiles::State,
        given: &[WeaponEvent],
    ) -> Result<Vec<Event>, Fault> {
        shots.restore_cooldown(ShotCooldown(14));
        self.visit(Visit::Weapons, Fault::Update)?;
        Ok(events(given)
            .into_iter()
            .map(|event| inject_occasion(self.fault, event))
            .collect())
    }
    fn service(&self, service: Option<Service>) -> RoomSoundService {
        let mut replies = EnumMap::from_fn(|_| Request::Absent);
        if self.fault == Some(Fault::Service) {
            replies[SoundGroup::Action] = Request::Cue(CueId::Door);
        }
        RoomSoundService::All(match service {
            None => EffectService::Withheld,
            Some(Service::Ordinary) => EffectService::Ordinary(replies),
        })
    }
}
fn inject_occasion(fault: Option<Fault>, event: Event) -> Event {
    match (fault, event) {
        (Some(Fault::FireOccasion), Event::FireSound { slot, offer }) => Event::FireSound {
            slot,
            offer: EffectOffer::new(offer.cue, EffectOccasion::Touchdown),
        },
        (Some(Fault::ImpactOccasion), Event::ImpactSound { slot, offer }) => Event::ImpactSound {
            slot,
            offer: EffectOffer::new(offer.cue, EffectOccasion::Touchdown),
        },
        (_, unchanged) => unchanged,
    }
}
fn refusal_reason(error: RunningWeaponRefusal<Fault, Fault, Fault>) -> Reason {
    use RunningRefusal::{Player, Population, Sound};
    use RunningWeaponRefusal::{Running, Weapons};
    match error {
        Weapons(f) => {
            assert_eq!(f, Fault::Update);
            Reason::Update
        }
        Running(Player(f)) => {
            assert_eq!(f, Fault::Movement);
            Reason::Movement
        }
        Running(Sound(f)) => {
            assert_eq!(f, EffectRefusal::UnknownOccasion);
            Reason::UnknownOccasion
        }
        Running(Population(Fault::Preparation)) => Reason::Preparation,
        Running(Population(f)) => {
            assert_eq!(f, Fault::Population);
            Reason::Population
        }
    }
}
struct TurnInput<'a> {
    turn: &'a PreparedTurn<'a>,
    attempt: &'a WeaponAttempt<'a>,
}
struct PreparedResult {
    weapons: RunningWeapons,
    events: Vec<Event>,
    running: play::RunningCandidates<(), u8, NoDeferred, u8>,
}
impl<I> From<RunningWeaponCandidates<I, u8, NoDeferred, u8>> for PreparedResult {
    fn from(candidate: RunningWeaponCandidates<I, u8, NoDeferred, u8>) -> Self {
        Self {
            weapons: candidate.weapons,
            events: candidate.events,
            running: play::RunningCandidates {
                inputs: (),
                population: candidate.running.population,
                player: candidate.running.player,
                encounter: candidate.running.encounter,
            },
        }
    }
}
fn select_actor(
    _: play::PopulationOffer,
    _: types::Position,
    input: &mut TurnInput<'_>,
) -> Result<u8, Fault> {
    input.attempt.visit(Visit::Prepare, Fault::Preparation)?;
    Ok(input.attempt.room.actor)
}
fn visit_actor(
    mut visit: PopulationVisit<'_, u8>,
    input: &mut TurnInput<'_>,
) -> Result<PopulationReceipt<u8, NoDeferred>, Fault> {
    input.turn.population_visit(input.attempt, &mut visit)
}
fn service_reason(error: EffectRefusal) -> Reason {
    assert_eq!(error, EffectRefusal::WrongQueue);
    Reason::WrongQueue
}
impl PreparedTurn<'_> {
    fn movement(&self, a: &WeaponAttempt<'_>, batch: &EffectBatch) -> Result<u8, Fault> {
        assert_eq!(batch.offers, self.offers);
        a.visit(Visit::Movement, Fault::Movement)?;
        Ok(a.room.movement.strict_add(1))
    }
    fn receive_weapon(
        &self,
        a: &WeaponAttempt<'_>,
        input: &projectiles::UpdateInput,
        shots: &mut projectiles::State,
    ) -> Result<Vec<Event>, Fault> {
        assert_eq!(input.cannon.pending_aim, a.room.weapons.pending_aim);
        assert_eq!(
            Some(WeaponOffer {
                mode: input.mode,
                clock: input.clock
            }),
            self.weapon.offer()
        );
        a.update(shots, self.events)
    }
    fn failure(
        a: &WeaponAttempt<'_>,
        sound: &RoomSound,
        error: RunningWeaponRefusal<Fault, Fault, Fault>,
    ) -> Reason {
        check_discard(a.room, sound, a.fault.unwrap());
        refusal_reason(error)
    }
    fn population_visit(
        &self,
        a: &WeaponAttempt<'_>,
        v: &mut PopulationVisit<'_, u8>,
    ) -> Result<PopulationReceipt<u8, NoDeferred>, Fault> {
        if self.mark.is_some() {
            v.shots.consume(ShotSlot::Slot0);
        }
        a.visit(Visit::Population, Fault::Population)?;
        Ok(receipt(v.selection.strict_add(1), self.actors))
    }

    fn schedule(
        &self,
        a: &WeaponAttempt<'_>,
        sound: &mut RoomSound,
    ) -> Result<PreparedResult, Reason> {
        let owner = PreparedPopulation {
            prepare: select_actor,
            visit: visit_actor,
        };
        let cut = RunningCut {
            population: self.population.schedule(owner),
            player: self.movement.player(|_, batch| self.movement(a, batch)),
            start: preparation().camera,
            contact_geometry: ContactGeometry::Available,
        };
        let visit = WeaponVisit::new(
            &a.room.weapons,
            self.weapon.offer(),
            || self.setup.input.input(),
            |input, shots| self.receive_weapon(a, &input, shots),
        );
        cut.run_prepared(
            visit,
            PreparationInput {
                inputs: TurnInput {
                    turn: self,
                    attempt: a,
                },
                preparation: preparation(),
            },
            sound,
        )
        .map_err(|error| Self::failure(a, sound, error))
    }

    fn attempt(&self, a: &WeaponAttempt<'_>) -> Result<PublishedTurn, Reason> {
        let mut sound = RoomSound::new(a.room.sender.clone());
        let candidate = self.schedule(a, &mut sound)?;
        if a.fault == Some(Fault::Service) {
            check_discard(a.room, &sound, Fault::Service);
        }
        let RoomSoundReport {
            sender,
            offers,
            writes,
        } = self.finish(a, sound)?;
        let running = candidate.running;
        Ok(PublishedTurn {
            room: PreparedRoom {
                sender,
                weapons: candidate.weapons,
                actor: running
                    .population
                    .as_ref()
                    .map(|owner| owner.candidate)
                    .unwrap_or(a.room.actor),
                movement: running.player.unwrap_or(a.room.movement),
            },
            events: candidate.events,
            offers,
            writes,
            receipt: running.population,
            player: running.player,
            encounter: running.encounter,
        })
    }

    fn finish(&self, a: &WeaponAttempt<'_>, sound: RoomSound) -> Result<RoomSoundReport, Reason> {
        sound
            .finish(
                None,
                &[],
                OrdinarySoundOffers {
                    warning: None,
                    held_drawing: None,
                    late_population: None,
                    service: a.service(self.service),
                },
            )
            .map_err(service_reason)
    }

    fn run(
        &self,
        room: &PreparedRoom,
        fault: Option<Fault>,
        visits: &[Visit],
    ) -> Result<PublishedTurn, Reason> {
        let (trace, observed) = mpsc::channel();
        let result = self.attempt(&WeaponAttempt { room, fault, trace });
        assert_eq!(observed.into_iter().collect::<Vec<_>>(), visits);
        result
    }
}
fn expected_mark(shots: &mut projectiles::State, mark: ShotConsumption) {
    let slot = ShotSlot::Slot0;
    let observed = match &shots.slots[slot] {
        ShotState::Flying { body, consumed } => {
            assert_eq!(*consumed, ShotConsumption::Available);
            Some(body)
        }
        ShotState::Free { .. } | ShotState::Impact { .. } => None,
    };
    let body = observed.expect("expected carried shot");
    shots.hold_shot(
        slot,
        ShotState::Flying {
            body: body.clone(),
            consumed: mark,
        },
        shots.count,
    );
}
impl WeaponOrderVector {
    fn entering(&self, setup: &WeaponBefore) -> PreparedRoom {
        let mut state = SenderCheckpoint::new(OfferCurrent {
            sounds: self.permission,
            ..OfferCurrent::ENABLED
        });
        for (&group, queue) in &self.before {
            state.senders[group].queue.clone_from(queue);
        }
        let shots = setup.state.state();
        assert_eq!(shots.cooldown, ShotCooldown(15));
        PreparedRoom {
            sender: EffectSender::restore(&weapon_bank(), state).unwrap(),
            weapons: RunningWeapons {
                shots,
                pending_aim: Some(FiringDirection::UpFacingRight),
            },
            actor: 3,
            movement: ENTERING_MOVEMENT,
        }
    }
    fn check_weapons(&self, room: &PreparedRoom, result: &PublishedTurn) {
        let mut expected = match self.weapon {
            Weapon::Held => room.weapons.clone(),
            Weapon::ShotsOnly | Weapon::WithCannon => RunningWeapons {
                shots: projectiles::State {
                    cooldown: ShotCooldown(14),
                    ..room.weapons.shots.clone()
                },
                pending_aim: None,
            },
        };
        assert_eq!(self.mark.is_some(), self.expected_mark.is_some());
        if let Some(mark) = self.expected_mark {
            assert_eq!(mark, ShotConsumption::Consumed);
            expected_mark(&mut expected.shots, mark);
        }
        assert_eq!(result.room.weapons, expected);
        self.check_owners(room, result);
    }
    fn check_owners(&self, room: &PreparedRoom, result: &PublishedTurn) {
        assert_eq!(result.events, events(&self.expected_events));
        assert_eq!(
            result.receipt,
            match self.population {
                Admission::Admitted => Some(OwnerCandidate {
                    candidate: 4,
                    deferred: NoDeferred
                }),
                Admission::Held => None,
            }
        );
        assert_eq!(
            result.player,
            match self.movement {
                Admission::Admitted => Some(8),
                Admission::Held => None,
            }
        );
        assert_eq!(result.encounter, PopulationEncounter::QUIET);
        assert_eq!(
            result.room.actor,
            match self.population {
                Admission::Held => room.actor,
                Admission::Admitted => 4,
            }
        );
        assert_eq!(
            result.room.movement,
            match self.movement {
                Admission::Held => room.movement,
                Admission::Admitted => 8,
            }
        );
    }
    fn check_sound(&self, room: &PreparedRoom, result: &PublishedTurn) {
        assert_eq!(result.offers, self.offers, "{}", self.id);
        let after = result.room.sender.state();
        assert_eq!(after.current, room.sender.state().current);
        for group in SoundGroup::IN_TURN_ORDER {
            let write = self
                .writes
                .as_ref()
                .map(|writes| *writes.get(&group).unwrap());
            assert_eq!(result.writes[group], write.map(Request::Cue));
            assert_eq!(
                after.request_lines[group],
                write.map(Request::Cue).unwrap_or(Request::Absent)
            );
            assert_eq!(
                after.senders[group].progress,
                write
                    .map(SenderProgress::AwaitCue)
                    .unwrap_or(SenderProgress::Ready)
            );
            assert_eq!(
                after.senders[group].queue,
                self.after.get(&group).cloned().unwrap_or_default()
            );
        }
    }
    fn check(&self, setup: &WeaponBefore) {
        assert_eq!(self.entries, ["RoomSoundWork"]);
        assert_ne!(self.id, "");
        let room = self.entering(setup);
        let turn = PreparedTurn {
            setup,
            weapon: self.weapon,
            population: self.population,
            movement: self.movement,
            events: &self.events,
            actors: &self.actors,
            mark: self.mark,
            service: self.service,
            offers: &self.offers,
        };
        let accepted = turn.run(&room, None, &self.expected_visits).unwrap();
        self.check_weapons(&room, &accepted);
        self.check_sound(&room, &accepted);
        match self.service {
            None => {
                assert_eq!(self.refusals.as_ref().map(Vec::len), None);
                assert_eq!(self.continuation.as_ref().map(|next| next.weapon), None);
                assert_eq!(self.writes, None);
            }
            Some(Service::Ordinary) => self.retry(&turn, &room, &accepted),
        }
    }
    fn retry(&self, turn: &PreparedTurn<'_>, room: &PreparedRoom, accepted: &PublishedTurn) {
        use Fault::{
            FireOccasion, ImpactOccasion, Movement, Population, Preparation, Service, Update,
        };
        let faults = self.refusals.as_ref().unwrap();
        let required = [
            Preparation,
            Update,
            FireOccasion,
            ImpactOccasion,
            Population,
            Movement,
            Service,
        ];
        assert_eq!(faults.len(), required.len());
        for fault in required {
            assert_eq!(faults.iter().filter(|f| f.inject == fault).count(), 1);
        }
        self.verify_retries(turn, room, accepted);
    }
    fn verify_retries(
        &self,
        turn: &PreparedTurn<'_>,
        room: &PreparedRoom,
        accepted: &PublishedTurn,
    ) {
        let next = self.continuation.as_ref().unwrap();
        next.check(turn.setup, accepted);
        for refusal in self.refusals.as_ref().unwrap() {
            let mut published = PublishedTurn::previous(room, accepted);
            let original = published.clone();
            assert_eq!(
                published.publish(turn, Some(refusal.inject), &refusal.visits),
                Err(refusal.reason)
            );
            assert_eq!(published, original);
            published
                .publish(turn, None, &self.expected_visits)
                .unwrap();
            self.check_sound(room, &published);
            assert_eq!(&published, accepted);
            next.check(turn.setup, &published);
        }
    }
}
impl PublishedTurn {
    fn publish(
        &mut self,
        turn: &PreparedTurn<'_>,
        fault: Option<Fault>,
        visits: &[Visit],
    ) -> Result<(), Reason> {
        *self = turn.run(&self.room, fault, visits)?;
        Ok(())
    }

    fn previous(room: &PreparedRoom, accepted: &Self) -> Self {
        Self {
            room: room.clone(),
            events: Vec::from([Event::PendingAimConsumed]),
            offers: accepted.offers.iter().rev().copied().collect(),
            writes: EnumMap::from_fn(|_| Some(Request::Absent)),
            receipt: Some(OwnerCandidate {
                candidate: room.actor,
                deferred: NoDeferred,
            }),
            player: Some(room.movement),
            encounter: accepted.encounter.clone(),
        }
    }
}

impl Continuation {
    fn check(&self, setup: &WeaponBefore, accepted: &PublishedTurn) {
        assert_eq!(self.weapon, Weapon::Held);
        assert_eq!(self.population, Admission::Held);
        assert_eq!(self.movement, Admission::Held);
        assert_eq!(self.expected_visits.len(), 0);
        assert_eq!(self.expected_events.len(), 0);
        assert_eq!(self.offers.len(), 0);
        assert_eq!(self.writes.len(), 0);
        let turn = PreparedTurn {
            setup,
            weapon: self.weapon,
            population: self.population,
            movement: self.movement,
            events: &[],
            actors: &[],
            mark: None,
            service: None,
            offers: &self.offers,
        };
        let next = turn
            .run(&accepted.room, None, &self.expected_visits)
            .unwrap();
        assert_eq!(next.room, accepted.room);
        assert_eq!(next.events, events(&self.expected_events));
        assert_eq!(next.offers, self.offers);
        assert_eq!(next.receipt, None);
        assert_eq!(next.player, None);
        for group in SoundGroup::IN_TURN_ORDER {
            assert_eq!(next.writes[group], None);
            assert_eq!(
                next.room.sender.state().senders[group].queue,
                self.after.get(&group).cloned().unwrap_or_default()
            );
        }
    }
}
#[test]
fn prepared_weapon_offers() {
    let companion: Companion =
        toml::from_str(&vector_file::companion("population-schedule").unwrap()).unwrap();
    let cases = vectors().weapon_offer_order;
    check_groups(&cases);
    check_limits(&cases);
    for case in cases {
        case.check(&companion.weapon_setup.before);
    }
}
fn require_case(
    cases: &vector_file::NonEmpty<WeaponOrderVector>,
    is_required: impl Fn(&WeaponOrderVector) -> bool,
) {
    assert_ne!(cases.iter().filter(|case| is_required(case)).count(), 0);
}
impl WeaponOrderVector {
    fn has_release_burst(&self) -> bool {
        self.events == [WeaponEvent::Fire, WeaponEvent::Protect, WeaponEvent::Impact]
            && self.population == Admission::Admitted
            && self.permission == Sounds::Enabled
            && self.service.is_none()
    }
    fn has_silent_mark(&self) -> bool {
        self.weapon == Weapon::Held && self.mark.is_some()
    }
}
fn check_groups(cases: &vector_file::NonEmpty<WeaponOrderVector>) {
    require_case(cases, |case| case.population == Admission::Held);
    require_case(cases, |case| case.permission == Sounds::Disabled);
    require_case(cases, |case| case.events == [WeaponEvent::Aim]);
    require_case(cases, |case| {
        case.events == [WeaponEvent::OtherImpact, WeaponEvent::Impact]
    });
    require_case(cases, |case| {
        case.events == [WeaponEvent::Fire, WeaponEvent::Protect]
    });
    require_case(cases, WeaponOrderVector::has_release_burst);
    require_case(cases, |case| case.source == Source::Recorded);
    require_case(cases, |case| case.service.is_some());
    require_case(cases, WeaponOrderVector::has_silent_mark);
    require_case(cases, |case| {
        case.events.contains(&WeaponEvent::SubstituteFire)
    });
}
fn check_limits(cases: &vector_file::NonEmpty<WeaponOrderVector>) {
    for cue in [CueId::BeamImpact, CueId::ShaftExplosion] {
        assert_ne!(
            cases
                .iter()
                .flat_map(|case| &case.offers)
                .filter(|offer| offer.cue == cue && offer.result == EffectDisposition::AtLimit)
                .count(),
            0
        );
    }
}
