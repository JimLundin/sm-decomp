use player::appearance::AppearanceContent;
use player::{HerPoses, PlayerContent, PlayerFrame, PlayerReport, State, Unplayed};
use sound::EffectBatch;
use types::{Position, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EarlyMiniMap {
    Absent,
    Present,
}

impl From<bool> for EarlyMiniMap {
    fn from(present: bool) -> Self {
        if present { Self::Present } else { Self::Absent }
    }
}

pub trait PlayerTurn {
    type Refusal;

    fn turn(
        self,
        inputs: &PlayerFrame,
        sound: Option<&mut EffectBatch>,
    ) -> Result<PlayerReport, Self::Refusal>;
}

pub struct Player<'a, W, P, A> {
    pub state: &'a State,
    pub world: &'a W,
    pub content: PlayerContent<'a, P, A>,
}

impl<W: World, P: HerPoses, A: AppearanceContent> PlayerTurn for Player<'_, W, P, A> {
    type Refusal = Unplayed<W::Reason>;

    fn turn(
        self,
        inputs: &PlayerFrame,
        sound: Option<&mut EffectBatch>,
    ) -> Result<PlayerReport, Self::Refusal> {
        self.state.frame((inputs, sound), self.world, self.content)
    }
}

pub struct RunningFrame<T> {
    pub player: T,
    pub map: EarlyMiniMap,
}

impl<T: PlayerTurn> RunningFrame<T> {
    pub fn run(
        self,
        inputs: &PlayerFrame,
        sound: Option<&mut EffectBatch>,
    ) -> Result<Running, T::Refusal> {
        let report = self.player.turn(inputs, sound)?;
        let mini_map = match self.map {
            EarlyMiniMap::Present => Some(report.after_moves()),
            EarlyMiniMap::Absent => None,
        };
        Ok(Running { report, mini_map })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Running {
    report: PlayerReport,
    mini_map: Option<Position>,
}

impl Running {
    #[must_use]
    pub const fn mini_map(&self) -> Option<Position> {
        self.mini_map
    }

    #[must_use]
    pub const fn camera(&self) -> &PlayerReport {
        &self.report
    }

    #[must_use]
    pub fn into_candidate(self) -> PlayerReport {
        self.report
    }
}
