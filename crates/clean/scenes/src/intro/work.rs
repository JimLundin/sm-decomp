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
    pub room: Option<Picture>,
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
        match self.frame_count {
            Parity::Even => Parity::Odd,
            Parity::Odd => Parity::Even,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamusTurn {
    Plays,
    Withheld,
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
    pub picture: Picture,
}

pub trait IntroRoomPlay {
    type Picture;

    fn turn(&mut self, turn: IntroRoomTurn) -> IntroRoomTurned<Self::Picture>;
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
        run.begin_work(state, cut);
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
    fn begin_work(&mut self, state: &mut IntroTiming<Picture>, cut: &IntroCut) {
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
            state.room = Some(started);
            self.events.push(IntroCutEvent::Installed(started));
        }
        if let Some(room) = state.scene.stage.room() {
            state.work = IntroWork::AwaitingRoom {
                room,
                frame: Box::new(frame),
            };
            return;
        }
        let report = self.completed(frame, &mut state.scene, EncounterReplies::QUIET);
        state.work = prepared(&state.scene, report, None);
    }

    // Spec: IntroRoomAdvances.
    fn advance_room<Room: IntroRoomPlay<Picture = Picture>>(
        &mut self,
        state: &mut IntroTiming<Picture>,
        cut: &IntroCut,
        room: &mut Room,
    ) {
        let IntroWork::AwaitingRoom { room: needed, .. } = state.work else {
            return;
        };
        if state.room != Some(needed) {
            self.events.push(IntroCutEvent::RoomRefused(needed));
            return;
        }
        let IntroWork::AwaitingRoom { frame, .. } =
            core::mem::replace(&mut state.work, IntroWork::AtRest)
        else {
            return;
        };
        let turn = room_turn(needed, state.scene.fight, cut);
        self.events.push(IntroCutEvent::RoomTurned(turn));
        let turned = room.turn(turn);
        self.events
            .extend(turned.sounds.into_iter().map(IntroCutEvent::RoomSound));
        let report = self.completed(*frame, &mut state.scene, turned.replies);
        state.work = prepared(&state.scene, report, Some(turned.picture));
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
            samus: match visible {
                FightVisibility::InFront => SamusTurn::Plays,
                FightVisibility::Hidden => SamusTurn::Withheld,
            },
            encounter: cut.encounter_parity(),
        },
        IntroRoom::Discovery => IntroRoomTurn::Discovery,
    }
}

fn prepared<Picture>(
    scene: &IntroState,
    report: IntroReport,
    room: Option<Picture>,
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
