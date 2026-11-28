//! The HUD's frame of play, its step outside play, and its meeting with the station's boss.
//!
//! The HUD plays after her moves, reading her position after them and the energy Health leaves.

use super::{Content, Fault, Rules};
use crate::production::ridley;
use boss_ceres_ridley::RidleyPlacing;
use interface_hud::{
    Ammunition, CancelButton, Controls, Countdown, CountdownInputs, CountdownRuns, Dropped, Energy,
    FinishedFrames, FrameInputs, FrameOutputs, MiniMapInputs, Mute, NewArea, OutOfPlayInputs,
    Reserve, SelectButton, StartTime, Status, StockAtStart,
};
use types::{Action, Facing, Pair, Parts};

/// What a frame of play brings the HUD from owners outside this loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HudFrame {
    /// Item select and item cancel this frame.
    pub buttons: (SelectButton, CancelButton),
    /// Her stock as the frame begins.
    pub stock_at_start: StockAtStart,
    /// Her energy capacity as the frame ends.
    pub capacity: u16,
    /// Her reserve tanks as the frame ends.
    pub reserve: Reserve,
    /// Her ammunition as the frame ends.
    pub ammunition: Ammunition,
    /// She has collected her map.
    pub map_collected: bool,
    /// Whether the scene runs the escape countdown this frame.
    pub countdown: CountdownRuns,
    /// The escape's scene starts the countdown this frame at this time, or not.
    pub countdown_starts: Option<StartTime>,
}

impl HudFrame {
    /// A new file's HUD as its play begins: no stock, reserve, ammunition or map, the capacity
    /// `progress` gives her, no buttons, and the escape countdown not started.
    #[must_use]
    pub fn new_file(progress: &run_progress::Progress) -> Option<Self> {
        let capacity = progress.inventory.capacity.0[run_progress::Supply::Energy].0;
        Some(Self {
            buttons: (SelectButton::NotPressed, CancelButton::NotPressed),
            stock_at_start: StockAtStart {
                counts: enum_map::EnumMap::default(),
                equipped: interface_hud::Equipped::default(),
            },
            capacity,
            reserve: Reserve {
                energy: 0,
                mode: interface_hud::ReserveMode::Manual,
            },
            ammunition: Ammunition::new(enum_map::EnumMap::default())?,
            map_collected: false,
            countdown: CountdownRuns::MaintainCountdown,
            countdown_starts: None,
        })
    }

    /// This frame's item select and cancel from a new file's bindings: Select selects and Y
    /// cancels, `pressed` as they go down and `held` while they stay down.
    #[must_use]
    pub const fn pressing(
        mut self,
        held: super::live::Joypad,
        pressed: super::live::Joypad,
    ) -> Self {
        use super::live::button;
        let select = if pressed.0 & button::SELECT.0 != 0 {
            SelectButton::Pressed
        } else {
            SelectButton::NotPressed
        };
        let cancel = if pressed.0 & button::Y.0 != 0 {
            CancelButton::Pressed
        } else if held.0 & button::Y.0 != 0 {
            CancelButton::Held
        } else {
            CancelButton::NotPressed
        };
        self.buttons = (select, cancel);
        self
    }

    pub(super) const fn during_elevator(mut self) -> Self {
        self.countdown = CountdownRuns::PresentationOnly;
        self.buttons = (SelectButton::NotPressed, CancelButton::NotPressed);
        self
    }
}

/// Whether an escape countdown has begun in `hud`: the doors read it to draw the countdown
/// through a passage and keep its colours lit.
pub(super) const fn countdown_begun(hud: &interface_hud::HudState) -> bool {
    matches!(hud.countdown, Countdown::Begun(_))
}

impl super::State {
    /// The HUD's frame of play, from `hud`, `samus` as the frame leaves her, where her moves
    /// left her and the `health` the frame leaves; State's HUD is not changed.
    pub(super) fn hud_frame(
        &self,
        hud: &HudFrame,
        samus: &samus_movement::Samus,
        after_moves: types::Position,
        health: samus_health::State,
        content: &Content,
        rules: &Rules,
    ) -> Result<(interface_hud::HudState, FrameOutputs), Fault> {
        let mut hud_state = self.hud.0.clone();
        let outputs = hud_state
            .frame_of_play(
                &rules.hud,
                &content.hud,
                &hud_inputs(hud, self, samus, after_moves, health, content),
            )
            .map_err(|_| Fault::Hud)?;
        Ok((hud_state, outputs))
    }

    /// Retain the ordinary room HUD and its completed-frame count when the elevator locks her.
    #[must_use]
    pub fn locked_hud(
        &self,
        content: &Content,
        frame: &HudFrame,
    ) -> (
        crate::production::blackout::LockedHud,
        crate::production::blackout::HudContent,
    ) {
        let centre = self.samus.movement.0.position;
        crate::production::blackout::LockedHud::from_ordinary(
            &self.hud,
            self.frame.count.0,
            (content.hud, content.map.clone(), self.passage.map_room),
            Pair {
                x: centre.x.pixel().0,
                y: centre.y.pixel().0,
            },
            self.health.0.energy.whole.get(),
            frame,
        )
    }

    /// The HUD meets the boss as his placing hands it on, outside a frame of play, in the room
    /// the door she touched leads to.
    pub(super) fn meet_the_boss(
        &mut self,
        placing: RidleyPlacing,
        content: &Content,
        rules: &Rules,
    ) {
        let room = self.passage.doorway.and_then(|doorway| doorway.map_room);
        self.hud.0.boss_blanks_the_map(
            &rules.hud,
            &content.hud,
            ridley::encountered(placing.boss),
            room.map_or(self.passage.map_room.cell, |room| room.cell),
        );
    }
}

/// What a passage's frame brings the HUD's step outside play.
pub(super) const fn out_of_play(report: &world_doors::Report) -> OutOfPlayInputs<'_> {
    OutOfPlayInputs {
        mini_map_turned_on: report.minimap_on,
        new_area: NewArea::SameArea,
        dropped: Dropped::Nothing,
    }
}

/// What the HUD reads this frame: her moves, the energy Health leaves, and its neighbours.
fn hud_inputs<'a>(
    hud: &HudFrame,
    state: &super::State,
    samus: &samus_movement::Samus,
    after_moves: types::Position,
    health: samus_health::State,
    content: &'a Content,
) -> FrameInputs<'a> {
    let (select, cancel) = hud.buttons;
    let pose = samus.pose;
    FrameInputs {
        frame: state.frame.count,
        stock_at_start: hud.stock_at_start,
        controls: Controls {
            select,
            cancel,
            // The player controls her in this loop, so only facing the screen stops a switch.
            can_switch: pose.facing != Facing::Screen,
        },
        mini_map: MiniMapInputs {
            runs: true,
            turned_on: false,
            position: Pair {
                x: after_moves.x.pixel().0,
                y: after_moves.y.pixel().0,
            },
            room: state.passage.map_room,
            map: &content.map,
            map_collected: hud.map_collected,
        },
        mother_brain_falls: false,
        status: Status {
            energy: Energy {
                now: health.energy.whole.get(),
                capacity: hud.capacity,
            },
            reserve: hud.reserve,
            ammunition: hud.ammunition,
        },
        collected: None,
        // Neither the grapple beam nor stopped time is in this loop.
        muted_by: match pose.action {
            Action::Spinning => Some(Mute::SpinJump),
            Action::WallJumping => Some(Mute::WallJump),
            Action::AgainstWall
            | Action::Crouching
            | Action::Falling
            | Action::Jumping
            | Action::Landing(_)
            | Action::Leaping
            | Action::Moonwalking
            | Action::Morphing
            | Action::Recoiling
            | Action::Rolling
            | Action::Running
            | Action::StandingUp
            | Action::Still
            | Action::TakingOff
            | Action::Turning(_)
            | Action::Unmorphing => None,
        },
        dropped_before_status_bar: Dropped::Nothing,
        dropped_after_status_bar: Dropped::Nothing,
        countdown: CountdownInputs {
            runs: hud.countdown,
            start: hud.countdown_starts,
            // The count as the last frame left it: this frame's isn't counted yet.
            finished: FinishedFrames(state.frame.finished_frames),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{content, hud_frame, inputs, rules, state};
    use super::super::{State, arrival, passage};
    use super::{HudFrame, countdown_begun};
    use interface_hud::{
        BegunCountdown, Countdown, CountdownAge, CountdownPlace, FrameOutputs, StartTime, TimeLeft,
    };
    use types::Pair;

    fn frame_of_play(state: &mut State, hud: &HudFrame) -> FrameOutputs {
        let passing = passage::Passing {
            actor_fetch: crate::production::played::passage::ActorFetch::Place,
            enemy_tiles: crate::production::played::passage::EnemyTileTransfer::Waiting,
            shaft_background: crate::production::played::room_tiles::ShaftBackground::Pending,
            shaft_raster: crate::production::played::passage::ShaftRaster::Pending,
            room_hdma: crate::production::played::passage::RoomHdma::Hold,
            work_begun: true,
            work_done: true,
            publishes: true,
            audio: passage::PassageAudio {
                shaft_reply: None,
                sounds_sent: true,
                music_ready: true,
            },
            random: None,
            start: arrival::Readiness::NotYet,
        };
        let outputs = state
            .step(
                &inputs(types::Buttons::default()),
                &passing,
                hud,
                &content(),
                &rules(),
            )
            .unwrap();
        outputs.hud.unwrap()
    }

    #[test]
    fn the_scenes_start_begins_the_countdown_the_doors_then_read() {
        let mut played = state(Vec::new());
        assert!(!countdown_begun(&played.hud.0));
        let start = StartTime::new(1, 0);
        frame_of_play(
            &mut played,
            &HudFrame {
                countdown_starts: start,
                ..hud_frame()
            },
        );
        assert!(countdown_begun(&played.hud.0));
    }

    #[test]
    fn a_running_countdown_takes_the_rhythm_of_the_count_of_finished_frames_state_carries() {
        let begun = BegunCountdown {
            time_left: TimeLeft::new(1, 0, 0).unwrap(),
            age: CountdownAge::new(16).unwrap(),
            place: CountdownPlace::new(Pair {
                x: 128 * 256,
                y: 128 * 256,
            })
            .unwrap(),
        };
        // The rhythm's first cell takes one hundredth and its second two.
        for (finished, left) in [(0, 5999), (1, 5998)] {
            let mut played = state(Vec::new());
            played.hud.0.countdown = Countdown::Begun(begun);
            played.frame.finished_frames = finished;
            frame_of_play(&mut played, &hud_frame());
            let Countdown::Begun(after) = played.hud.0.countdown else {
                panic!("the countdown stays begun");
            };
            assert_eq!(after.time_left.hundredths(), left);
        }
    }
}

/// The HUD's pictures and each area's map, admitted from their imported content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudContent {
    /// The status bar's pictures.
    pub pictures: interface_hud::HudPictures,
    /// Each mapped area's map.
    pub maps: Vec<(data::room::Area, interface_hud::HerMap)>,
}

impl HudContent {
    /// The HUD's own pictures and maps from `pictures` and `maps`; `None` for a map cell that
    /// names no picture.
    #[must_use]
    pub fn admit(pictures: &data::hud::HudPictures, maps: &data::map::AreaMaps) -> Option<Self> {
        use interface_hud::{Icons, MapCellSet, MapPictures};
        let p = pictures;
        let pictures = interface_hud::HudPictures {
            blank: p.blank,
            digits: p.digits,
            full_tank: p.full_tank,
            empty_tank: p.empty_tank,
            reserve_sign: p.reserve_sign,
            icons: Icons {
                missiles: p.icons.missiles,
                super_missiles: p.icons.super_missiles,
                power_bombs: p.icons.power_bombs,
                grapple_beam: p.icons.grapple_beam,
                x_ray_scope: p.icons.x_ray_scope,
            },
            map_blank: p.map_blank,
            diagonal: p.diagonal,
        };
        let mut converted = Vec::new();
        for map in &maps.0 {
            let mut pictures = MapPictures::default();
            for y in 0_usize..32 {
                for x in 0_usize..66 {
                    let index = (x / 32)
                        .saturating_mul(0x400)
                        .saturating_add(y.saturating_mul(32))
                        .saturating_add(x % 32);
                    let value = if index < 0x800 {
                        map.tiles.get(index)
                    } else {
                        map.beyond.get(index.saturating_sub(0x800))
                    }?;
                    pictures.set(map_place(x, y), data::hud::look(*value)?);
                }
            }
            let mut charted = MapCellSet::default();
            for (y, row) in map.station.0.iter().enumerate() {
                for x in 0..64 {
                    charted.set(map_place(x, y), (row & (1_u64 << x)) != 0);
                }
            }
            converted.push((map.area, interface_hud::HerMap { pictures, charted }));
        }
        Some(Self {
            pictures,
            maps: converted,
        })
    }

    /// Her map of `area`.
    #[must_use]
    pub fn map_of(&self, area: data::room::Area) -> Option<&interface_hud::HerMap> {
        self.maps
            .iter()
            .find(|(each, _)| *each == area)
            .map(|(_, map)| map)
    }
}

/// The HUD's place of map cell (`x`, `y`).
#[must_use]
pub fn map_place(x: usize, y: usize) -> interface_hud::Place {
    Pair {
        x: i32::try_from(x).unwrap_or(i32::MAX),
        y: i32::try_from(y).unwrap_or(i32::MAX),
    }
}

/// The opening HUD of a new file, from its imported cells; `None` for a colour set out of range.
#[must_use]
pub(super) fn opening(
    asset: &data::assets::start::Hud,
) -> Option<(interface_hud::OpeningFrame, interface_hud::OpeningPreview)> {
    use interface_hud::{ColourSet, HudGrid, OpeningFrame, Place, PreviewCell, Tile};
    let tile = |cell: data::assets::start::HudCell| -> Option<Tile> {
        Some(Tile::new(cell.look, ColourSet::new(cell.colours)?))
    };
    let [upper, lower @ ..] = &asset.frame;
    let upper_row = upper
        .iter()
        .copied()
        .map(tile)
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    let [[first, ..], ..] = lower;
    let mut lower_rows = HudGrid::filled(tile(*first)?);
    for (y, row) in (0..).zip(lower) {
        for (x, &cell) in (0..).zip(row) {
            lower_rows.set(Place { x, y }, tile(cell)?);
        }
    }
    Some((
        OpeningFrame {
            upper_row,
            lower_rows,
        },
        asset
            .preview
            .map(|row| row.map(|look| look.map_or(PreviewCell::Empty, PreviewCell::Shows))),
    ))
}
