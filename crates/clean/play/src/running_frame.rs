use player::PlayerReport;
use serde::Deserialize;
use types::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum EarlyMiniMap {
    Absent,
    Present,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Running {
    report: PlayerReport,
    mini_map: Option<Position>,
}

impl Running {
    #[must_use]
    pub const fn new(report: PlayerReport, map: EarlyMiniMap) -> Self {
        let mini_map = match map {
            EarlyMiniMap::Present => Some(report.after_moves()),
            EarlyMiniMap::Absent => None,
        };
        Self { report, mini_map }
    }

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
