use data::assets::world::doorways::RIDLEY_TO_ESCAPE_58;
use game::production::played::{ShaftBackground, passage::EnemyTileTransfer};
use rooms::doors::{ContentsProgress, Doors, Passage, PassagePublication, PassageWork, Phase};
use serde::{Deserialize, Serialize};
use session::modes::WorkStart;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PassageTiming {
    room_set: u64,
    population: u64,
    ready: u64,
    slide_end: u64,
    enemy_sheets: Option<u64>,
    shaft_effects: Option<u64>,
    service: Option<std::ops::Range<u64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    early_fade: Vec<u64>,
}

impl PassageTiming {
    pub(super) fn is_valid(&self) -> bool {
        self.room_set > 0
            && self.room_set <= self.population
            && self.population <= self.ready
            && self.ready <= self.slide_end
            && self
                .enemy_sheets
                .iter()
                .all(|cut| (1..self.room_set).contains(cut))
            && self
                .shaft_effects
                .iter()
                .all(|&cut| self.population < cut && cut < self.ready)
            && self
                .service
                .iter()
                .all(|service| self.slide_end < service.start && !service.is_empty())
            && self
                .early_fade
                .iter()
                .all(|&cut| cut > 0 && cut < self.room_set)
            && self.early_fade.is_sorted_by(u64::lt)
    }

    const fn contents(&self, cut: u64) -> ContentsWork {
        ContentsWork {
            progress: if cut >= self.population {
                ContentsProgress::Population
            } else {
                self.before_population(cut)
            },
            ready: if cut >= self.ready {
                PassageWork::Ready
            } else {
                PassageWork::Pending
            },
        }
    }

    const fn before_population(&self, cut: u64) -> ContentsProgress {
        if cut >= self.room_set {
            ContentsProgress::RoomSet
        } else {
            ContentsProgress::BeforeSet
        }
    }

    fn fade(&self, cut: u64) -> PassageWork {
        if self.early_fade.contains(&cut) {
            PassageWork::Ready
        } else {
            PassageWork::Pending
        }
    }

    fn work_start(&self, cut: u64, ordinary: WorkStart) -> WorkStart {
        match &self.service {
            Some(service) => self.service_start(service, cut, ordinary),
            None => self.slide_start(cut, ordinary),
        }
    }

    fn service_start(
        &self,
        service: &std::ops::Range<u64>,
        cut: u64,
        ordinary: WorkStart,
    ) -> WorkStart {
        if service.contains(&cut) {
            WorkStart::Continues
        } else {
            self.service_end_start(service, cut, ordinary)
        }
    }

    const fn service_end_start(
        &self,
        service: &std::ops::Range<u64>,
        cut: u64,
        ordinary: WorkStart,
    ) -> WorkStart {
        if cut == service.end {
            WorkStart::Began
        } else {
            self.slide_start(cut, ordinary)
        }
    }

    const fn slide_start(&self, cut: u64, ordinary: WorkStart) -> WorkStart {
        if cut == self.slide_end {
            WorkStart::Continues
        } else {
            ordinary
        }
    }

    const fn shaft_background(&self, cut: u64) -> ShaftBackground {
        match self.shaft_effects {
            Some(effects) => self.effects_background(effects, cut),
            None => self.background_ready(cut),
        }
    }

    const fn effects_background(&self, effects: u64, cut: u64) -> ShaftBackground {
        if effects == cut {
            ShaftBackground::EffectsTransferred
        } else {
            self.prepared_background(cut)
        }
    }

    const fn prepared_background(&self, cut: u64) -> ShaftBackground {
        if self.population == cut {
            ShaftBackground::EffectsPrepared
        } else {
            self.background_ready(cut)
        }
    }

    const fn background_ready(&self, cut: u64) -> ShaftBackground {
        if self.ready == cut {
            ShaftBackground::BackgroundTransferred
        } else {
            ShaftBackground::Pending
        }
    }
}

const fn turn_start(previous: &oracle_record::FrameRecord) -> WorkStart {
    if super::finished(previous) {
        WorkStart::Began
    } else {
        WorkStart::Continues
    }
}

const fn turn_publication(current: &oracle_record::FrameRecord) -> PassagePublication {
    if super::finished(current) {
        PassagePublication::Publishes
    } else {
        PassagePublication::Held
    }
}

fn enemy_tiles(passage: Option<&PassageTiming>, cut: u64) -> EnemyTileTransfer {
    if passage.and_then(|timing| timing.enemy_sheets) == Some(cut) {
        EnemyTileTransfer::Published
    } else {
        EnemyTileTransfer::Waiting
    }
}

const fn shaft_background(passage: Option<&PassageTiming>, cut: u64) -> ShaftBackground {
    match passage {
        Some(timing) => timing.shaft_background(cut),
        None => ShaftBackground::Pending,
    }
}

pub(super) struct RoomWork {
    pub(super) began: WorkStart,
    pub(super) contents: ContentsWork,
    pub(super) enemy_tiles: EnemyTileTransfer,
    pub(super) shaft_background: ShaftBackground,
    pub(super) publishes: PassagePublication,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ReturnTiming {
    #[default]
    Available,
    AwaitingPublication,
}

struct FadeAdvance {
    next: ReturnTiming,
    ready: PassageWork,
}

#[derive(Clone, Copy)]
pub(crate) struct CutTiming {
    pub(crate) ready: PassageWork,
    pub(crate) publishes: PassagePublication,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ContentsWork {
    pub(crate) progress: ContentsProgress,
    pub(crate) ready: PassageWork,
}

impl CutTiming {
    pub(crate) fn contents_work(
        self,
        fetching: PassageWork,
        native: Option<ContentsWork>,
    ) -> ContentsWork {
        match native {
            Some(observed) => observed,
            None => ContentsWork {
                progress: ContentsProgress::BeforeSet,
                ready: if self.ready == PassageWork::Ready {
                    self.ready
                } else {
                    fetching
                },
            },
        }
    }
}

impl ReturnTiming {
    pub(super) fn room_work(
        &mut self,
        doors: &Doors,
        turn: &super::rows::Turn<'_>,
        schedule: &std::collections::BTreeMap<String, PassageTiming>,
    ) -> Result<RoomWork, crate::replay::result::Outcome> {
        let super::rows::RowLocation {
            row,
            local_cut: cut,
        } = turn.place;
        let missing = || crate::replay::result::Outcome::Unsupported {
            cut: Some(turn.cut),
            dependency: format!("passage work timing for {row}"),
        };
        let passage = match doors {
            Doors::Play => None,
            Doors::Passing(_) => Some(schedule.get(row).ok_or_else(missing)?),
        };
        let began = match passage {
            Some(timing) => timing.work_start(cut, turn_start(turn.previous)),
            None => turn_start(turn.previous),
        };
        let early = match passage {
            Some(timing) => timing.fade(cut),
            None => PassageWork::Pending,
        };
        let platform = self.at(doors, turn_publication(turn.current), early);
        let fetching = super::platform::contents_readiness(doors);
        let milestone = match fetching {
            PassageWork::Ready => passage.map(|timing| timing.contents(cut)),
            PassageWork::Pending => None,
        };
        Ok(RoomWork {
            began,
            contents: platform.contents_work(fetching, milestone),
            publishes: platform.publishes,
            enemy_tiles: enemy_tiles(passage, cut),
            shaft_background: shaft_background(passage, cut),
        })
    }

    fn at(
        &mut self,
        doors: &Doors,
        publication: PassagePublication,
        fade: PassageWork,
    ) -> CutTiming {
        let early = if doors.doorway() == Some(RIDLEY_TO_ESCAPE_58)
            && matches!(
                doors,
                Doors::Passing(Passage {
                    phase: Phase::Darkening(_),
                    ..
                })
            ) {
            fade
        } else {
            PassageWork::Pending
        };
        let FadeAdvance { next, ready } = self.advance(publication, early);
        *self = next;
        CutTiming {
            ready,
            publishes: publication,
        }
    }

    const fn advance(self, publication: PassagePublication, ready: PassageWork) -> FadeAdvance {
        match (self, publication, ready) {
            (Self::Available, PassagePublication::Publishes, _) => FadeAdvance {
                next: Self::Available,
                ready: PassageWork::Ready,
            },
            (Self::AwaitingPublication, PassagePublication::Publishes, _) => FadeAdvance {
                next: Self::Available,
                ready: PassageWork::Pending,
            },
            (Self::Available, PassagePublication::Held, PassageWork::Ready) => FadeAdvance {
                next: Self::AwaitingPublication,
                ready: PassageWork::Ready,
            },
            (next, PassagePublication::Held, _) => FadeAdvance {
                next,
                ready: PassageWork::Pending,
            },
        }
    }
}

#[cfg(test)]
mod tests;
