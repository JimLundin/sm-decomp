use serde::{Deserialize, Serialize};
use sound::{MusicReply, MusicRequest};
use types::{Parity, SoundRequest};

use crate::intro::frame::{AdvancePress, EncounterReplies, HeldFrame, ScriptContext, begin_frame};
use crate::intro::permissions::CutPermissions;
use crate::intro::report::{DiscoveryRequest, FlashbackRequest, IntroEvent, IntroReport};
use crate::intro::state::{FightVisibility, IntroRoom, IntroState};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntroTiming<Picture> {
    pub scene: IntroState,
    pub room: Option<IntroRoom>,
    pub work: IntroWork<Picture>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntroWork<Picture> {
    AtRest,
    AwaitingRoom {
        room: IntroRoom,
        frame: Box<HeldFrame>,
    },
    AwaitingPublication(Box<PreparedFrame<Picture>>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreparedFrame<Picture> {
    pub scene: IntroState,
    pub report: IntroReport,
    pub room: Option<RoomPicture<Picture>>,
}

/// The room's part of a prepared frame, after the frame's final fight visibility has chosen
/// which contributions show. A suppressed contribution is absent, not carried hidden.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPicture<Picture> {
    pub encounter: Picture,
    pub samus: Option<Picture>,
    pub shots: Option<Picture>,
}

/// What the room's turn drew, kept apart so the Intro can choose what is shown.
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
    // Spec: VisibleFightTurn.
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

impl SamusTurn {
    #[must_use]
    pub const fn plays(self) -> bool {
        matches!(self, Self::Plays)
    }

    #[must_use]
    pub const fn draws_after(self, cue: Option<crate::flashback::FightCue>) -> bool {
        self.plays() && !matches!(cue, Some(crate::flashback::FightCue::HideSamus))
    }

    #[must_use]
    pub const fn of(visible: FightVisibility) -> Self {
        match visible {
            FightVisibility::InFront => Self::Plays,
            FightVisibility::Hidden => Self::Withheld,
        }
    }
}

impl From<FightVisibility> for SamusTurn {
    fn from(visible: FightVisibility) -> Self {
        Self::of(visible)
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
    pub sounds: Vec<SoundRequest>,
    pub picture: RoomContributions<Picture>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installation {
    Accepted,
    Refused,
}

/// What the Intro asks its room's owner to install, with what the room starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntroInstallation {
    /// The fight starts at the picture's height after the stage step, so the background keeps
    /// the position it already has.
    Fight {
        height: i16,
    },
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

/// What the room's turn answers: the scene after the stage step, with its dissolve, and the
/// stage step's report, with the fight hide and Discovery finish requests it already made.
#[derive(Clone, Copy, Debug)]
pub struct IntroRoomContext<'a> {
    pub scene: &'a IntroState,
    pub report: &'a IntroReport,
}

/// The room owner the Intro drives. The Intro asks it to install a room when the stage starts
/// one, and asks for a turn only of a room whose installation it accepted.
///
/// A refused turn leaves the frame waiting for the room; the refusal itself stays with the
/// owner's caller.
pub trait IntroRoomPlay {
    type Picture;
    type Refusal;

    fn install(&mut self, request: IntroInstallation) -> Installation;

    /// # Errors
    ///
    /// The owner's refusal when it can't play the room's turn.
    fn turn(
        &mut self,
        turn: IntroRoomTurn,
        context: IntroRoomContext<'_>,
    ) -> Result<IntroRoomTurned<Self::Picture>, Self::Refusal>;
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
    RoomSound(SoundRequest),
    Published(Box<PreparedFrame<Picture>>),
}

pub fn take_cut<Room: IntroRoomPlay>(
    state: &mut IntroTiming<Room::Picture>,
    cut: &IntroCut,
    script: ScriptContext<'_>,
    room: &mut Room,
) -> Vec<IntroCutEvent<Room::Picture>> {
    let mut run = CutRun {
        script,
        events: Vec::new(),
    };
    if cut.permissions.new_work.offered() {
        run.begin_work(state, cut, room);
    }
    if cut.permissions.room_advance.offered() {
        run.advance_room(state, cut, room);
    }
    if cut.permissions.publication.offered() {
        run.publish(state);
    }
    run.events
}

struct CutRun<'cut, Picture> {
    script: ScriptContext<'cut>,
    events: Vec<IntroCutEvent<Picture>>,
}

impl<Picture> CutRun<'_, Picture> {
    // Spec: IntroWorkBegins.
    fn begin_work<Room: IntroRoomPlay<Picture = Picture>>(
        &mut self,
        state: &mut IntroTiming<Picture>,
        cut: &IntroCut,
        room: &mut Room,
    ) {
        if !matches!(state.work, IntroWork::AtRest) {
            return;
        }
        self.events.extend([
            IntroCutEvent::Sampled {
                pressed: cut.pressed,
                music: cut.music.clone(),
            },
            IntroCutEvent::DrawAsked,
        ]);
        let frame = begin_frame(&mut state.scene, cut.pressed, &cut.music, self.script).hold();
        self.deliver(&frame.stage_step, Delivered::NOTHING);
        if let Some(started) = frame
            .stage_step
            .events
            .iter()
            .copied()
            .find_map(room_started)
        {
            self.install(state, started, room);
        }
        let needed = final_turn_room(&frame.stage_step).or_else(|| state.scene.stage.room());
        if let Some(needed) = needed {
            state.work = IntroWork::AwaitingRoom {
                room: needed,
                frame: Box::new(frame),
            };
            return;
        }
        let report = self.completed(frame, &mut state.scene, EncounterReplies::QUIET);
        state.work = prepared(&state.scene, report, None);
    }

    // Spec: IntroRoomAdvances. A room counts as installed only once its owner accepts it.
    fn install<Room: IntroRoomPlay<Picture = Picture>>(
        &mut self,
        state: &mut IntroTiming<Picture>,
        started: IntroRoom,
        room: &mut Room,
    ) {
        match room.install(IntroInstallation::starting(started, &state.scene)) {
            Installation::Accepted => {
                state.room = Some(started);
                self.events.push(IntroCutEvent::Installed(started));
            }
            Installation::Refused => {
                self.events
                    .push(IntroCutEvent::InstallationRefused(started));
            }
        }
    }

    // Spec: IntroRoomAdvances.
    fn advance_room<Room: IntroRoomPlay<Picture = Picture>>(
        &mut self,
        state: &mut IntroTiming<Picture>,
        cut: &IntroCut,
        room: &mut Room,
    ) {
        let IntroWork::AwaitingRoom {
            room: needed,
            ref frame,
        } = state.work
        else {
            return;
        };
        if state.room != Some(needed) {
            self.events.push(IntroCutEvent::RoomRefused(needed));
            return;
        }
        let turn = room_turn(needed, state.scene.fight, cut);
        let context = IntroRoomContext {
            scene: &state.scene,
            report: &frame.stage_step,
        };
        let Ok(turned) = room.turn(turn, context) else {
            self.events.push(IntroCutEvent::RoomRefused(needed));
            return;
        };
        let IntroWork::AwaitingRoom { frame, .. } =
            core::mem::replace(&mut state.work, IntroWork::AtRest)
        else {
            return;
        };
        self.events.push(IntroCutEvent::RoomTurned(turn));
        self.events
            .extend(turned.sounds.into_iter().map(IntroCutEvent::RoomSound));
        let report = self.completed(*frame, &mut state.scene, turned.replies);
        let picture = shown_room(needed, state.scene.fight, turned.picture);
        state.work = prepared(&state.scene, report, Some(picture));
    }

    // Spec: IntroPicturePublishes.
    fn publish(&mut self, state: &mut IntroTiming<Picture>) {
        let IntroWork::AwaitingPublication(_) = state.work else {
            return;
        };
        if let IntroWork::AwaitingPublication(frame) =
            core::mem::replace(&mut state.work, IntroWork::AtRest)
        {
            self.events.push(IntroCutEvent::Published(frame));
        }
    }

    fn completed(
        &mut self,
        frame: HeldFrame,
        scene: &mut IntroState,
        replies: EncounterReplies,
    ) -> IntroReport {
        let before = Delivered::of(&frame.stage_step);
        let report = frame.finish(scene, self.script, replies);
        self.deliver(&report, before);
        report
    }

    fn deliver(&mut self, report: &IntroReport, before: Delivered) {
        let music = report.music.iter().skip(before.music).cloned();
        self.events.extend(music.map(IntroCutEvent::Music));
        let scene = report.events.iter().skip(before.events).copied();
        self.events.extend(scene.map(IntroCutEvent::Scene));
    }
}

// Spec: VisibleFightTurn.
const fn room_turn(room: IntroRoom, visible: FightVisibility, cut: &IntroCut) -> IntroRoomTurn {
    match room {
        IntroRoom::Fight => IntroRoomTurn::Fight {
            samus: SamusTurn::of(visible),
            encounter: cut.encounter_parity(),
        },
        IntroRoom::Discovery => IntroRoomTurn::Discovery,
    }
}

// Spec: VisibleFightTurn. The fight's visibility after the encounter's reply decides whether
// Samus and her shots are drawn. The encounter's own art is always kept.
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
    let (samus, shots) = match (room, visible) {
        (IntroRoom::Fight, FightVisibility::Hidden) => (None, None),
        (IntroRoom::Fight, FightVisibility::InFront)
        | (IntroRoom::Discovery, FightVisibility::InFront | FightVisibility::Hidden) => {
            (Some(samus), Some(shots))
        }
    };
    RoomPicture {
        encounter,
        samus,
        shots,
    }
}

fn prepared<Picture>(
    scene: &IntroState,
    report: IntroReport,
    room: Option<RoomPicture<Picture>>,
) -> IntroWork<Picture> {
    IntroWork::AwaitingPublication(Box::new(PreparedFrame {
        scene: scene.clone(),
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

    const fn of(report: &IntroReport) -> Self {
        Self {
            events: report.events.len(),
            music: report.music.len(),
        }
    }
}

// Spec: IntroRoomAdvances. The room a final show or hide closes takes its turn first.
fn final_turn_room(stage_step: &IntroReport) -> Option<IntroRoom> {
    stage_step.events.iter().copied().find_map(room_finished)
}

const fn room_finished(event: IntroEvent) -> Option<IntroRoom> {
    match event {
        IntroEvent::Flashback(FlashbackRequest::HideFightSamusAndShots) => Some(IntroRoom::Fight),
        IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery) => Some(IntroRoom::Discovery),
        IntroEvent::Flashback(FlashbackRequest::StartZebesFight)
        | IntroEvent::Discovery(DiscoveryRequest::StartDiscovery)
        | IntroEvent::TextCleared
        | IntroEvent::Click
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::PictureSelected(_)
        | IntroEvent::FlashingLightsBegin
        | IntroEvent::Layout(_)
        | IntroEvent::TextUpdates(_) => None,
    }
}

const fn room_started(event: IntroEvent) -> Option<IntroRoom> {
    match event {
        IntroEvent::Flashback(FlashbackRequest::StartZebesFight) => Some(IntroRoom::Fight),
        IntroEvent::Discovery(DiscoveryRequest::StartDiscovery) => Some(IntroRoom::Discovery),
        IntroEvent::Flashback(FlashbackRequest::HideFightSamusAndShots)
        | IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery)
        | IntroEvent::TextCleared
        | IntroEvent::Click
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::PictureSelected(_)
        | IntroEvent::FlashingLightsBegin
        | IntroEvent::Layout(_)
        | IntroEvent::TextUpdates(_) => None,
    }
}

#[must_use]
pub fn return_dissolve(
    mut requests: impl Iterator<Item = FlashbackRequest>,
) -> crate::flashback::ReturnDissolve {
    use crate::flashback::ReturnDissolve;
    if requests.any(|request| request == FlashbackRequest::HideFightSamusAndShots) {
        ReturnDissolve::ReachesZero
    } else {
        ReturnDissolve::Continuing
    }
}
