use serde::{Deserialize, Serialize};
use sound::{EffectOffer, MusicReply, MusicRequest};
use types::Parity;

use crate::fade_rhythm::Rules;
use crate::intro::content::IntroContent;
use crate::intro::frame::{AdvancePress, EncounterReplies, HeldFrame, ScriptContext, begin_frame};
use crate::intro::permissions::CutPermissions;
use crate::intro::report::{DiscoveryRequest, FlashbackRequest, IntroEvent, IntroReport};
use crate::intro::state::{FightVisibility, IntroRoom, IntroStage, IntroState};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroTiming<Picture> {
    pub scene: IntroState,
    pub room: Option<IntroRoom>,
    pub work: IntroWork<Picture>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub enum Publication {
    None,
    Pending,
    Published,
}

impl<Picture> IntroTiming<Picture> {
    #[must_use]
    pub const fn publication(&self) -> Publication {
        match self.work {
            IntroWork::AwaitingPublication(_) => Publication::Pending,
            IntroWork::AtRest
            | IntroWork::AwaitingSceneEnd { .. }
            | IntroWork::AwaitingRoom { .. } => Publication::None,
        }
    }

    fn await_work(&mut self, work: IntroWork<Picture>) {
        self.work = work;
    }

    const fn install_room(&mut self, room: IntroRoom) {
        self.room = Some(room);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroWork<Picture> {
    AtRest,
    AwaitingSceneEnd {
        kind: SceneWorkKind,
        frame: Box<HeldFrame>,
        sample: IntroSample,
    },
    AwaitingRoom {
        room: IntroRoom,
        frame: Box<HeldFrame>,
        sample: IntroSample,
    },
    AwaitingPublication(Box<PreparedFrame<Picture>>),
}

impl<Picture> IntroWork<Picture> {
    fn held(
        needed: Option<IntroRoom>,
        kind: SceneWorkKind,
        frame: HeldFrame,
        sample: IntroSample,
    ) -> Self {
        match needed {
            Some(requirement) => Self::AwaitingRoom {
                room: requirement,
                frame: Box::new(frame),
                sample,
            },
            None => Self::AwaitingSceneEnd {
                kind,
                frame: Box::new(frame),
                sample,
            },
        }
    }

    #[must_use]
    pub const fn awaited_room(&self) -> Option<IntroRoom> {
        match self {
            Self::AwaitingRoom { room, .. } => Some(room),
            Self::AtRest | Self::AwaitingSceneEnd { .. } | Self::AwaitingPublication(_) => None,
        }
        .copied()
    }

    #[must_use]
    pub fn room_frame(&self) -> Option<&HeldFrame> {
        match self {
            Self::AwaitingRoom { frame, .. } => Some(frame),
            Self::AtRest | Self::AwaitingSceneEnd { .. } | Self::AwaitingPublication(_) => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SceneWorkKind {
    OpeningSetup,
    SceneOnly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroSample {
    pub pressed: AdvancePress,
    pub music: MusicReply,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedFrame<Picture> {
    pub scene: IntroState,
    pub sample: IntroSample,
    pub report: IntroReport,
    pub room: Option<RoomPicture<Picture>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPicture<Picture> {
    pub encounter: Picture,
    pub samus: Option<Picture>,
    pub shots: Option<Picture>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomContributions<Picture> {
    pub encounter: Picture,
    pub samus: Picture,
    pub shots: Picture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroCut {
    pub permissions: CutPermissions,
    pub pressed: AdvancePress,
    pub music: MusicReply,
    pub frame_count: Parity,
}

impl IntroCut {
    #[must_use]
    pub const fn encounter_parity(&self) -> Parity {
        encounter_parity(self.frame_count)
    }
}

#[must_use]
pub const fn encounter_parity(frame_count: Parity) -> Parity {
    match frame_count {
        Parity::Even => Parity::Odd,
        Parity::Odd => Parity::Even,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamusTurn {
    Plays,
    Withheld,
}

impl crate::intro::frame::FrameAwaitingReply<'_> {
    #[must_use]
    pub const fn samus_turn(&self) -> SamusTurn {
        SamusTurn::of(self.state().fight)
    }
}

impl SamusTurn {
    #[must_use]
    pub const fn should_play(self) -> bool {
        matches!(self, Self::Plays)
    }

    #[must_use]
    pub const fn should_draw_after(self, cue: Option<crate::flashback::FightCue>) -> bool {
        self.should_play() && !matches!(cue, Some(crate::flashback::FightCue::HideSamus))
    }

    #[must_use]
    pub const fn of(visible: FightVisibility) -> Self {
        match visible {
            FightVisibility::InFront => Self::Plays,
            FightVisibility::Hidden => Self::Withheld,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroRoomTurn {
    Fight { samus: SamusTurn, encounter: Parity },
    Discovery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroRoomTurned<Picture> {
    pub replies: EncounterReplies,
    pub sounds: Vec<EffectOffer>,
    pub picture: RoomContributions<Picture>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installation {
    Accepted,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroInstallation {
    Fight { height: i16 },
    Discovery,
}

impl IntroInstallation {
    #[must_use]
    pub const fn room(self) -> IntroRoom {
        match self {
            Self::Fight { .. } => IntroRoom::Fight,
            Self::Discovery => IntroRoom::Discovery,
        }
    }

    const fn starting(room: IntroRoom, scene: &IntroState) -> Self {
        match room {
            IntroRoom::Fight => Self::Fight {
                height: scene.height,
            },
            IntroRoom::Discovery => Self::Discovery,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct IntroRoomContext<'a> {
    pub scene: &'a IntroState,
    pub report: &'a IntroReport,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntroCutEvent<Picture> {
    Sampled {
        pressed: AdvancePress,
        music: MusicReply,
    },
    DrawAsked,
    Scene(IntroEvent),
    Music(MusicRequest),
    Installed(IntroRoom),
    InstallationRefused(IntroRoom),
    RoomRefused(IntroRoom),
    RoomTurned(IntroRoomTurn),
    RoomSound(EffectOffer),
    WorkCompleted,
    Published(Box<PreparedFrame<Picture>>),
}

pub fn take_cut<'cut, Picture>(
    state: &'cut mut IntroTiming<Picture>,
    cut: &'cut IntroCut,
    script: ScriptContext<'cut>,
) -> CutInstallation<'cut, Picture> {
    let mut run = CutRun {
        content: script.content,
        rules: script.rules,
        events: Vec::new(),
    };
    let started =
        if cut.permissions.new_work.is_offered() && matches!(state.work, IntroWork::AtRest) {
            run.begin_work(state, cut)
        } else {
            None
        };
    CutInstallation {
        taking: CutTaking { state, cut, run },
        started,
    }
}

struct CutTaking<'cut, Picture> {
    state: &'cut mut IntroTiming<Picture>,
    cut: &'cut IntroCut,
    run: CutRun<'cut, Picture>,
}

#[must_use]
pub struct CutInstallation<'cut, Picture> {
    taking: CutTaking<'cut, Picture>,
    started: Option<IntroRoom>,
}

impl<'cut, Picture> CutInstallation<'cut, Picture> {
    pub fn install(
        self,
        room: impl FnOnce(IntroInstallation) -> Installation,
    ) -> CutRoomTurn<'cut, Picture> {
        let Self {
            taking:
                CutTaking {
                    state,
                    cut,
                    mut run,
                },
            started,
        } = self;
        if let Some(room_started) = started {
            run.install(state, room_started, room);
        }
        if cut.permissions.scene_work_end.is_offered() {
            run.end_scene_work(state);
        }
        CutRoomTurn {
            taking: CutTaking { state, cut, run },
        }
    }
}

#[must_use]
pub struct CutRoomTurn<'cut, Picture> {
    taking: CutTaking<'cut, Picture>,
}

impl<Picture> CutRoomTurn<'_, Picture> {
    pub fn turn(
        self,
        room: impl FnOnce(IntroRoomTurn, IntroRoomContext<'_>) -> Option<IntroRoomTurned<Picture>>,
    ) -> Vec<IntroCutEvent<Picture>> {
        let CutTaking {
            state,
            cut,
            mut run,
        } = self.taking;
        if cut.permissions.room_advance.is_offered() {
            run.advance_room(state, cut, room);
        }
        if cut.permissions.publication.is_offered() {
            run.publish(state);
        }
        run.events
    }
}

struct CutRun<'cut, Picture> {
    content: &'cut IntroContent,
    rules: Rules,
    events: Vec<IntroCutEvent<Picture>>,
}

impl<Picture> CutRun<'_, Picture> {
    const fn script(&self) -> ScriptContext<'_> {
        ScriptContext {
            content: self.content,
            rules: self.rules,
        }
    }

    fn begin_work(
        &mut self,
        state: &mut IntroTiming<Picture>,
        cut: &IntroCut,
    ) -> Option<IntroRoom> {
        let sample = IntroSample {
            pressed: cut.pressed,
            music: cut.music.clone(),
        };
        self.sampled(&sample);
        let kind = if state.scene.stage == IntroStage::Begins {
            SceneWorkKind::OpeningSetup
        } else {
            SceneWorkKind::SceneOnly
        };
        let frame = begin_frame(
            &mut state.scene,
            sample.pressed,
            &sample.music,
            self.script(),
        )
        .hold();
        self.deliver(
            &frame.stage_step,
            Delivered::NOTHING,
            Delivered::before_scene_end(&frame.stage_step, kind),
        );
        let started = find_room_transition(&frame.stage_step, RoomTransition::Install);
        let needed = find_room_transition(&frame.stage_step, RoomTransition::FinalTurn)
            .or_else(|| state.scene.stage.room());
        state.await_work(IntroWork::held(needed, kind, frame, sample));
        started
    }

    fn sampled(&mut self, sample: &IntroSample) {
        self.events.extend([
            IntroCutEvent::Sampled {
                pressed: sample.pressed,
                music: sample.music.clone(),
            },
            IntroCutEvent::DrawAsked,
        ]);
    }

    fn end_scene_work(&mut self, state: &mut IntroTiming<Picture>) {
        if !matches!(state.work, IntroWork::AwaitingSceneEnd { .. }) {
            return;
        }
        if let IntroWork::AwaitingSceneEnd {
            kind,
            frame,
            sample,
        } = core::mem::replace(&mut state.work, IntroWork::AtRest)
        {
            let delivered = Delivered::before_scene_end(&frame.stage_step, kind);
            let report = frame.finish(&mut state.scene, self.script(), EncounterReplies::QUIET);
            self.deliver_completed(&report, delivered);
            state.await_work(prepared(&state.scene, sample, report, None));
        }
    }

    fn install(
        &mut self,
        state: &mut IntroTiming<Picture>,
        started: IntroRoom,
        room: impl FnOnce(IntroInstallation) -> Installation,
    ) {
        match room(IntroInstallation::starting(started, &state.scene)) {
            Installation::Accepted => {
                state.install_room(started);
                self.events.push(IntroCutEvent::Installed(started));
            }
            Installation::Refused => {
                self.events
                    .push(IntroCutEvent::InstallationRefused(started));
            }
        }
    }

    fn advance_room(
        &mut self,
        state: &mut IntroTiming<Picture>,
        cut: &IntroCut,
        room: impl FnOnce(IntroRoomTurn, IntroRoomContext<'_>) -> Option<IntroRoomTurned<Picture>>,
    ) {
        match &state.work {
            IntroWork::AwaitingRoom {
                room: needed,
                frame,
                sample: _,
            } if state.room == Some(*needed) => {
                let turn = room_turn(*needed, state.scene.fight, cut);
                let context = IntroRoomContext {
                    scene: &state.scene,
                    report: &frame.stage_step,
                };
                match room(turn, context) {
                    Some(turned) => self.complete_room_turn(state, turn, turned),
                    None => self.events.push(IntroCutEvent::RoomRefused(*needed)),
                }
            }
            IntroWork::AwaitingRoom {
                room: needed,
                frame: _,
                sample: _,
            } => {
                self.events.push(IntroCutEvent::RoomRefused(*needed));
            }
            IntroWork::AtRest
            | IntroWork::AwaitingSceneEnd { .. }
            | IntroWork::AwaitingPublication(_) => {}
        }
    }

    fn complete_room_turn(
        &mut self,
        state: &mut IntroTiming<Picture>,
        turn: IntroRoomTurn,
        turned: IntroRoomTurned<Picture>,
    ) {
        if let IntroWork::AwaitingRoom {
            room: needed,
            frame: waiting_frame,
            sample,
        } = core::mem::replace(&mut state.work, IntroWork::AtRest)
        {
            self.events.push(IntroCutEvent::RoomTurned(turn));
            self.events
                .extend(turned.sounds.into_iter().map(IntroCutEvent::RoomSound));
            let delivered = Delivered::of(&waiting_frame.stage_step);
            let report = waiting_frame.finish(&mut state.scene, self.script(), turned.replies);
            let picture = shown_room(needed, state.scene.fight, turned.picture);
            self.deliver_completed(&report, delivered);
            state.await_work(prepared(&state.scene, sample, report, Some(picture)));
        }
    }

    fn publish(&mut self, state: &mut IntroTiming<Picture>) {
        if !matches!(state.work, IntroWork::AwaitingPublication(_)) {
            return;
        }
        if let IntroWork::AwaitingPublication(frame) =
            core::mem::replace(&mut state.work, IntroWork::AtRest)
        {
            self.events.push(IntroCutEvent::Published(frame));
        }
    }

    fn deliver_completed(&mut self, report: &IntroReport, before: Delivered) {
        self.deliver(report, before, Delivered::of(report));
        self.events.push(IntroCutEvent::WorkCompleted);
    }

    fn deliver(&mut self, report: &IntroReport, before: Delivered, through: Delivered) {
        let music = report
            .music
            .iter()
            .take(through.music)
            .skip(before.music)
            .cloned();
        self.events.extend(music.map(IntroCutEvent::Music));
        let scene = report
            .events
            .iter()
            .take(through.events)
            .skip(before.events)
            .copied();
        self.events.extend(scene.map(IntroCutEvent::Scene));
    }
}

const fn room_turn(room: IntroRoom, visible: FightVisibility, cut: &IntroCut) -> IntroRoomTurn {
    match room {
        IntroRoom::Fight => IntroRoomTurn::Fight {
            samus: SamusTurn::of(visible),
            encounter: cut.encounter_parity(),
        },
        IntroRoom::Discovery => IntroRoomTurn::Discovery,
    }
}

fn shown_room<Picture>(
    room: IntroRoom,
    visible: FightVisibility,
    drawn: RoomContributions<Picture>,
) -> RoomPicture<Picture> {
    let RoomContributions {
        encounter,
        samus,
        shots,
    } = drawn;
    match (room, visible) {
        (IntroRoom::Fight, FightVisibility::Hidden) => RoomPicture {
            encounter,
            samus: None,
            shots: None,
        },
        (IntroRoom::Fight, FightVisibility::InFront)
        | (IntroRoom::Discovery, FightVisibility::InFront | FightVisibility::Hidden) => {
            RoomPicture {
                encounter,
                samus: Some(samus),
                shots: Some(shots),
            }
        }
    }
}

fn prepared<Picture>(
    scene: &IntroState,
    sample: IntroSample,
    report: IntroReport,
    room: Option<RoomPicture<Picture>>,
) -> IntroWork<Picture> {
    IntroWork::AwaitingPublication(Box::new(PreparedFrame {
        scene: scene.clone(),
        sample,
        report,
        room,
    }))
}

#[derive(Clone, Copy)]
struct Delivered {
    events: usize,
    music: usize,
}

impl Delivered {
    const NOTHING: Self = Self {
        events: 0,
        music: 0,
    };

    const fn before_scene_end(report: &IntroReport, kind: SceneWorkKind) -> Self {
        match kind {
            SceneWorkKind::OpeningSetup => Self {
                events: report.events.len(),
                music: 0,
            },
            SceneWorkKind::SceneOnly => Self::of(report),
        }
    }

    const fn of(report: &IntroReport) -> Self {
        Self {
            events: report.events.len(),
            music: report.music.len(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoomTransition {
    Install,
    FinalTurn,
}

fn find_room_transition(report: &IntroReport, transition: RoomTransition) -> Option<IntroRoom> {
    report
        .events
        .iter()
        .copied()
        .filter_map(RoomMove::from_event)
        .find(|movement| movement.transition == transition)
        .map(|movement| movement.room)
}

struct RoomMove {
    room: IntroRoom,
    transition: RoomTransition,
}

impl RoomMove {
    const fn from_event(event: IntroEvent) -> Option<Self> {
        match event {
            IntroEvent::Flashback(FlashbackRequest::StartZebesFight) => Some(Self {
                room: IntroRoom::Fight,
                transition: RoomTransition::Install,
            }),
            IntroEvent::Flashback(FlashbackRequest::HideFightActors) => Some(Self {
                room: IntroRoom::Fight,
                transition: RoomTransition::FinalTurn,
            }),
            IntroEvent::Discovery(DiscoveryRequest::StartDiscovery) => Some(Self {
                room: IntroRoom::Discovery,
                transition: RoomTransition::Install,
            }),
            IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery) => Some(Self {
                room: IntroRoom::Discovery,
                transition: RoomTransition::FinalTurn,
            }),
            IntroEvent::TextCleared
            | IntroEvent::Effect(_)
            | IntroEvent::EquipmentSet(_)
            | IntroEvent::PictureSelected(_)
            | IntroEvent::FlashingLightsBegin
            | IntroEvent::Layout(_)
            | IntroEvent::TextUpdates(_) => None,
        }
    }
}

#[must_use]
pub fn return_dissolve(requests: &[FlashbackRequest]) -> crate::flashback::ReturnDissolve {
    use crate::flashback::ReturnDissolve;
    if requests.contains(&FlashbackRequest::HideFightActors) {
        ReturnDissolve::ReachesZero
    } else {
        ReturnDissolve::Continuing
    }
}
