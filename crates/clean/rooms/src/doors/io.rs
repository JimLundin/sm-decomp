use camera::{ExposureTurn, ViewPosition};
use enum_map::Enum;
use render::level_lines::{BackPreparation, PassagePicture, ShaftDeparture};
use render::{PALETTE_SLOTS, Palettes};
use sound::{EffectOffer, MusicReply, MusicRequest};
use types::{DoorwayId, Fixed, Heading, Pair, Position, Px, Set, Side};

use crate::doors::colours::ColourGroup;
use crate::doors::contents::{ContentsOpportunity, ContentsProgress, ContentsTransition};
use crate::doors::load::{CompletionRefusal, RoomLoadCompletion};
use crate::doors::music::RoomMusic;
use crate::doors::passage::{Arrival, Doors, EscapeContext, Passage};
use crate::doors::touch::FrameOfPlay;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub samus: Position,
    pub seen: Pair<Px>,
    pub camera: Position,
    pub palettes: Palettes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inputs<'a> {
    pub play: FrameOfPlay<'a>,
    pub turn_ready: PassageWork,
    pub publishes: PassagePublication,
    pub sounds_sent: PassageSounds,
    pub timer_running: PassageTimer,
    pub doorway: Option<Arrival>,
    pub groups: [ColourGroup; PALETTE_SLOTS],
    pub music_reply: &'a MusicReply,
    pub room_music: &'a RoomMusic,
    pub contents: ContentsProgress,
    pub escape: EscapeContext,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PassageWork {
    Pending,
    Ready,
}

impl PassageWork {
    #[must_use]
    pub const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }

    #[must_use]
    pub const fn finishing(self) -> Finishing {
        match self {
            Self::Ready => Finishing::Finished,
            Self::Pending => Finishing::Overrun,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PassagePublication {
    Held,
    Publishes,
}

impl PassagePublication {
    #[must_use]
    pub const fn should_publish(self) -> bool {
        matches!(self, Self::Publishes)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PassageSounds {
    Pending,
    Sent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PassageTimer {
    Dormant,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PassageMiniMap {
    Unchanged,
    TurnOn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorActivity {
    Play,
    Passing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum PassageLineEffects {
    Continue,
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum)]
pub enum Activity {
    Blocks,
    Drawn,
    Enemies,
    Projectiles,
    Tiles,
    Timer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassageSoundPermission {
    Hold,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamusSound {
    AtTheDoor,
    SpinAgain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlideScreen {
    Front,
    Sprites,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finishing {
    Overrun,
    Finished,
    Restarts(SlideScreen),
}

impl Finishing {
    #[must_use]
    pub const fn after_shaft_publication(self, publication: Option<PassagePublication>) -> Self {
        match publication {
            Some(PassagePublication::Held) => Self::Overrun,
            Some(PassagePublication::Publishes) | None => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub passing: DoorActivity,
    pub runs: Set<Activity>,
    pub load: Option<DoorwayId>,
    pub lines_end: PassageLineEffects,
    pub music: Vec<MusicRequest>,
    pub sound_offer: Option<EffectOffer>,
    pub sound_permission: Option<PassageSoundPermission>,
    pub samus_sound: Option<SamusSound>,
    pub finishing: Finishing,
    pub minimap_on: PassageMiniMap,
    pub layer_2: Option<Pair<Fixed>>,
    pub contents: Vec<ContentsOpportunity>,
    pub population_draws: u16,
    pub exposure: ExposureTurn,
    pub picture: PassagePicture,
    pub aligned_start: Option<Position>,
    pub shaft_departure: Option<ShaftDeparture>,
    pub back: Option<BackPreparation>,
}

impl Report {
    pub const fn request_load(&mut self, doorway: DoorwayId) {
        self.load = Some(doorway);
    }

    #[must_use]
    pub fn play() -> Self {
        Self::blank(
            DoorActivity::Play,
            Finishing::Finished,
            PassagePicture::FollowsDestination,
        )
    }

    pub(crate) fn of_passage(finishing: Finishing, picture: PassagePicture) -> Self {
        Self::blank(DoorActivity::Passing, finishing, picture)
    }

    fn blank(passing: DoorActivity, finishing: Finishing, picture: PassagePicture) -> Self {
        Self {
            passing,
            runs: Set::default(),
            load: None,
            lines_end: PassageLineEffects::Continue,
            music: Vec::new(),
            sound_offer: None,
            sound_permission: None,
            samus_sound: None,
            finishing,
            minimap_on: PassageMiniMap::Unchanged,
            layer_2: None,
            contents: Vec::new(),
            population_draws: 0,
            exposure: ExposureTurn::Hold,
            picture,
            aligned_start: None,
            shaft_departure: None,
            back: None,
        }
    }

    pub(crate) fn offer(&mut self, transition: &ContentsTransition) {
        self.contents.clone_from(&transition.opportunities);
    }

    pub(crate) fn draw_population(&mut self, music: &mut Vec<MusicRequest>, draws: u16) {
        self.music.append(music);
        self.population_draws = draws;
    }

    pub(crate) const fn run(&mut self, runs: Set<Activity>) {
        self.runs = runs;
    }

    pub(crate) const fn end_lines(&mut self) {
        self.lines_end = PassageLineEffects::End;
    }

    pub(crate) const fn ask_load(&mut self, doorway: DoorwayId) {
        self.load = Some(doorway);
    }

    pub(crate) const fn slid(&mut self, step: Pair<Fixed>, service_view: Position) {
        self.layer_2 = Some(step);
        self.exposure = ExposureTurn::Slide(ViewPosition(service_view));
    }

    pub(crate) const fn set_off(&mut self, aligned_start: Position, way: Heading) {
        match (self.exposure, way) {
            (ExposureTurn::Slide(service), Heading::Left) => {
                self.depart(service, Side::Left, aligned_start);
            }
            (ExposureTurn::Slide(service), Heading::Right) => {
                self.depart(service, Side::Right, aligned_start);
            }
            _ => {}
        }
    }

    const fn depart(&mut self, service: ViewPosition, travel: Side, aligned_start: Position) {
        self.exposure = ExposureTurn::Depart { service, travel };
        self.aligned_start = Some(aligned_start);
    }

    pub(crate) fn down_the_shaft(&mut self) {
        self.shaft_departure = self
            .aligned_start
            .map(|aligned_start| ShaftDeparture { aligned_start });
        self.back = self
            .exposure
            .service_view()
            .map(|service| BackPreparation::ShaftSlide(service.position()));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnansweredRoomLoad {
    pub doorway: DoorwayId,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum RoomLoadRequest {
    None,
    Offered(DoorwayId),
    AwaitingReply(DoorwayId),
}

impl RoomLoadRequest {
    const fn settle(&mut self) {
        *self = Self::None;
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct StepParts {
    pub doors: Doors,
    pub scene: Scene,
    pub report: Report,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Exports {
    doors: Doors,
    pub scene: Scene,
    pub report: Report,
    room_load: RoomLoadRequest,
}

impl AsRef<Report> for Exports {
    fn as_ref(&self) -> &Report {
        &self.report
    }
}

impl Exports {
    pub(crate) const fn of_step(
        doors: Doors,
        scene: Scene,
        report: Report,
        asked_load: Option<DoorwayId>,
    ) -> Self {
        Self {
            doors,
            scene,
            report,
            room_load: match asked_load {
                Some(doorway) => RoomLoadRequest::Offered(doorway),
                None => RoomLoadRequest::None,
            },
        }
    }

    #[must_use]
    pub const fn doors(&self) -> &Doors {
        &self.doors
    }

    pub fn into_parts(self) -> Result<StepParts, UnansweredRoomLoad> {
        match self.room_load {
            RoomLoadRequest::None => Ok(StepParts {
                doors: self.doors,
                scene: self.scene,
                report: self.report,
            }),
            RoomLoadRequest::Offered(doorway) | RoomLoadRequest::AwaitingReply(doorway) => {
                Err(UnansweredRoomLoad { doorway })
            }
        }
    }

    pub const fn room_load(&mut self) -> Option<PendingRoomLoad<'_>> {
        let Doors::Passing(passage) = &mut self.doors else {
            return None;
        };
        let RoomLoadRequest::Offered(doorway) = self.room_load else {
            return None;
        };
        self.room_load = RoomLoadRequest::AwaitingReply(doorway);
        Some(PendingRoomLoad {
            doorway,
            passage,
            request: &mut self.room_load,
        })
    }
}

#[derive(Debug)]
#[must_use]
pub struct PendingRoomLoad<'e> {
    doorway: DoorwayId,
    passage: &'e mut Passage,
    request: &'e mut RoomLoadRequest,
}

impl PendingRoomLoad<'_> {
    #[must_use]
    pub const fn doorway(&self) -> DoorwayId {
        self.doorway
    }

    pub fn loaded(self, reply: Option<RoomLoadCompletion>) -> Result<(), CompletionRefusal> {
        self.request.settle();
        let completion = reply.ok_or(CompletionRefusal::Missing)?;
        let asked = self.doorway;
        if completion.doorway == asked {
            self.passage.accept_load(completion);
            Ok(())
        } else {
            Err(CompletionRefusal::OtherDoorway {
                asked,
                completed: completion.doorway,
            })
        }
    }

    pub const fn failed(self) {
        self.request.settle();
    }
}

impl Passage {
    fn accept_load(&mut self, completion: RoomLoadCompletion) {
        self.pending_music = completion.placement_music;
        self.pending_draws = completion.pending_draws;
        self.contents = ContentsProgress::BeforeSet;
    }
}
