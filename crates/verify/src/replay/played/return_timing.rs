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
    pub(super) fn valid(&self) -> bool {
        self.room_set > 0
            && self.room_set <= self.population
            && self.population <= self.ready
            && self.ready <= self.slide_end
            && self
                .enemy_sheets
                .is_none_or(|cut| (1..self.room_set).contains(&cut))
            && self
                .shaft_effects
                .is_none_or(|cut| self.population < cut && cut < self.ready)
            && self
                .service
                .as_ref()
                .is_none_or(|service| self.slide_end < service.start && !service.is_empty())
            && self
                .early_fade
                .iter()
                .all(|&cut| cut > 0 && cut < self.room_set)
            && self.early_fade.is_sorted_by(|left, right| left < right)
    }

    const fn contents(&self, cut: u64) -> ContentsWork {
        ContentsWork {
            progress: if cut >= self.population {
                ContentsProgress::Population
            } else if cut >= self.room_set {
                ContentsProgress::RoomSet
            } else {
                ContentsProgress::BeforeSet
            },
            ready: if cut >= self.ready {
                PassageWork::Ready
            } else {
                PassageWork::Pending
            },
        }
    }

    fn work_start(&self, cut: u64, ordinary: WorkStart) -> WorkStart {
        match &self.service {
            Some(service) if service.contains(&cut) => WorkStart::Continues,
            Some(service) if cut == service.end => WorkStart::Began,
            _ if cut == self.slide_end => WorkStart::Continues,
            _ => ordinary,
        }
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
        native.unwrap_or(ContentsWork {
            progress: ContentsProgress::BeforeSet,
            ready: if self.ready == PassageWork::Ready {
                self.ready
            } else {
                fetching
            },
        })
    }
}

impl ReturnTiming {
    pub(super) fn room_work(
        &mut self,
        doors: &Doors,
        turn: &super::rows::Turn<'_>,
        schedule: &std::collections::BTreeMap<String, PassageTiming>,
    ) -> Result<RoomWork, crate::replay::result::Outcome> {
        let (row, cut) = turn.place;
        let passage = match doors {
            Doors::Play => None,
            Doors::Passing(_) => Some(schedule.get(row).ok_or_else(|| {
                crate::replay::result::Outcome::Unsupported {
                    cut: Some(turn.cut),
                    dependency: format!("passage work timing for {row}"),
                }
            })?),
        };
        let start = if super::finished(turn.previous) {
            WorkStart::Began
        } else {
            WorkStart::Continues
        };
        let began = passage.map_or(start, |timing| timing.work_start(cut, start));
        let publication = if super::finished(turn.current) {
            PassagePublication::Publishes
        } else {
            PassagePublication::Held
        };
        let early = if passage.is_some_and(|timing| timing.early_fade.contains(&cut)) {
            PassageWork::Ready
        } else {
            PassageWork::Pending
        };
        let platform = self.at(doors, publication, early);
        let fetching = super::platform::contents_readiness(doors);
        let milestone = match fetching {
            PassageWork::Ready => passage.map(|timing| timing.contents(cut)),
            PassageWork::Pending => None,
        };
        Ok(RoomWork {
            began,
            contents: platform.contents_work(fetching, milestone),
            publishes: platform.publishes,
            enemy_tiles: if passage.and_then(|timing| timing.enemy_sheets) == Some(cut) {
                EnemyTileTransfer::Published
            } else {
                EnemyTileTransfer::Waiting
            },
            shaft_background: match passage {
                Some(timing) if timing.shaft_effects == Some(cut) => {
                    ShaftBackground::EffectsTransferred
                }
                Some(timing) if timing.shaft_effects.is_some() && timing.population == cut => {
                    ShaftBackground::EffectsPrepared
                }
                Some(timing) if timing.ready == cut => ShaftBackground::BackgroundTransferred,
                Some(_) | None => ShaftBackground::Pending,
            },
        })
    }

    fn at(
        &mut self,
        doors: &Doors,
        publication: PassagePublication,
        fade: PassageWork,
    ) -> CutTiming {
        let darkening = doors.doorway() == Some(RIDLEY_TO_ESCAPE_58)
            && matches!(
                doors,
                Doors::Passing(Passage {
                    phase: Phase::Darkening(_),
                    ..
                })
            );
        let early = darkening && fade == PassageWork::Ready;
        let publishes = publication == PassagePublication::Publishes;
        let ready = *self == Self::Available && (publishes || early);
        if publishes {
            *self = Self::Available;
        } else if ready {
            *self = Self::AwaitingPublication;
        }
        CutTiming {
            ready: if ready {
                rooms::doors::PassageWork::Ready
            } else {
                rooms::doors::PassageWork::Pending
            },
            publishes: publication,
        }
    }
}

#[cfg(test)]
mod tests;
