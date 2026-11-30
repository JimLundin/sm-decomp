//! A run from the console's power-on: the front end's boot, then its screens from the title on
//! (`screens`), compared at each cut through the options' hand-on to the intro and on through
//! the intro, the flight and Ceres.
//!
//! The run admits the power-on State itself: of cut 0 it reads only where the next cut's
//! interval begins, as its work RAM is the emulator's power-on fill. Each cut borrows the inputs
//! [`BORROWED`] names. The movie's pad is read from the title on: the settle clears the game's
//! own latch, so the boot's presses reach no screen.
//!
//! Compared at each cut: while the logo is still to come, only whether the screen is blank, as
//! the level under the blank first comes from the platform's power-on value; after that the
//! screen, blank or lit, and its level. The count of finished frames at finished cuts and while
//! the sound loads, and once the game settles from the third cut after the upload's end: the
//! settle clears the count's memory through the upload's cut and the two after it. The hold's
//! frames left while the logo is held before and after the frame.

use super::intro::{Part, Scenes};
use super::platform::{Controller, polled};
use super::screens::{self, Asked, Borrowed, Queues};
use super::{Report, Stop, rows::Rows, word};
use crate::replay::compare::{CompareFault, Observation, compare};
use crate::replay::{data_failure, result::Outcome, unencodable};
use crate::source;
use crate::source::{NUM_DEMO_SETS, SAMUS_PROFILE};
use front_end::{Cartridge, CartridgeFrame, Content, FrameInput, Rules};
use game::exact::save_files::{Format, profile_bytes};
use game::production::played::front_end;
use game::state::video::{DMA_CHANNELS, DmaChannel, Registers, Video};
use import::rom::Rom;
use oracle_record::{ApuAccess, ApuAccessKind, FrameRecord};
use screens_boot::{DriverUpload, PowerOnStage, PowerOnState};
use std::path::Path;
use types::file_select::Slot;
use types::light::ScreenLight;
use types::save_files::{BatteryImage, RunSnapshot};

/// The logo's timer: the hold's frames left.
const HOLD_LEFT: source::WramWord = source::WramWord {
    name: "LOGO_TIMER",
    offset: 0x0DE2,
};

/// The display register's forced blank bit and its brightness.
const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0F;

/// The upload's cut and the two after it, where the settle's clear is under way.
const CLEARING: u64 = 3;

/// The APU ports the upload's end is written to: the driver's entry on ports 2 and 3, then 0 on
/// port 1, where a block of data has a size above 0.
const ENTRY_PORTS: [u8; 2] = [2, 3];
const SIZE_PORT: u8 = 1;

/// The rules the run plays: the game as it ships.
const RULES: Rules = Rules::REFERENCE;

/// Inputs a power-on run reads from the record at each cut, because their owner is outside the
/// rungs (decisions 35 and 37). A power-on run holds nothing from a seed.
pub(super) const BORROWED: &[&str] = &[
    "lag: whether each cut's frame of work finished, a vblank without NMI as not finished",
    "the boot's driver upload ended in the frame (CPU and audio timing until T1), from the interval's APU port writes: looked for at every cut, and an end outside the sound's load is bad data",
    "lag from the title on: how many frames of work finished in the interval, from the cut kind and the indexed extra requested NMI inside an interval; the total interrupt count must cover the work",
    "the random number as the game settles (game-random's seeding of the boot), read from the record as the title begins",
    "audio from the intro on: whether a track waits and the sound count read by Samus at the start of her playable turn",
    "T1 timing of an interrupted fight frame, from its CPU program counter and calling stack",
    "the initial platform battery; its startup scan finishes when the boot hands over to the title",
    "flight and Ceres: NMI work boundaries, audio queue replies, room setup readiness and passage fetch timing",
    "lag: completed shaft background work during the interrupted contents fetch",
    "room passages: the random number at frame start; escape countdown initiation until the boss owns the start",
    "shaft departure: vblank end, staged save and publication timing",
    "station and flight: T1 work completion and post-service music queue reply",
    "Landing Site: accepted and selected bytes during direct DMA",
];

/// Play the power-on row `row` from power-on through `end`, the intro's scenes imported from
/// the player's ROM at `rom`. A run from a later cut has no State to admit: nothing reads the
/// power-on's State from a record.
pub(super) fn play(
    rows: &mut Rows<'_>,
    rom: &Path,
    row: &str,
    start: u64,
    end: u64,
) -> Result<Report, Outcome> {
    let report = |held, stop| Report {
        row: row.to_owned(),
        start,
        held,
        stop,
        seed_held: &[],
        borrowed: BORROWED,
        masked: &[
            "room tiles, sprite pixels, non-weapon sprite attributes and layer mirrors (E1, E2, E3 and E4)",
            "partly written palette, text and sprite shadow buffers inside an interrupted stage or drawing pass (T1)",
            "the unproduced retained tail of room memory and the opening palette transfers (T1)",
            "flight sprites, station lettering, layer mirrors and preparation transfers outside the current rendering checks",
            "the random number at lag cuts during flight (T1)",
            "departure cinematics: in-progress setup transfers, flash scanline composition and retained HDMA channels 2 and 3",
        ],
    };
    if start != 0 {
        let later = Outcome::Unsupported {
            cut: Some(start),
            dependency: "a power-on run from a later cut".into(),
        };
        return Ok(report(0, Stop::At(later)));
    }
    let mut previous = rows.record(0)?;
    let mut run = Run::begin(rom, &previous, rows, row)?;
    run.compare_carried_hardware(&previous, 0)?;
    let mut held = 0;
    let mut began = previous.clone();
    for cut in 1..=end {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "played rows join"));
        }
        if super::flight::starts(&previous.wram)? {
            return Ok(report(
                held,
                Stop::At(Outcome::Difference {
                    cut,
                    field: "flight.active".into(),
                }),
            ));
        }
        if let Err(outcome) = run.step(&began, &previous, &current, cut) {
            return Ok(report(held, Stop::At(outcome)));
        }
        held = held.saturating_add(1);
        if cut < end
            && let Some(continuation) = run.flight(&current, cut)?
        {
            let (more, stop) = run.continue_flight(
                continuation,
                rows,
                rom,
                current,
                cut.saturating_add(1)..=end,
            )?;
            return Ok(report(held.saturating_add(more), stop));
        }
        if super::finished(&current) {
            began = current.clone();
        }
        previous = current;
    }
    Ok(report(held, Stop::End))
}

/// The front end's State and content, the intro's reader, the cut the upload ended at, and from
/// the title on the controller, the queues at the last finished cut and the sounds played since
/// it.
#[derive(Clone)]
struct Run {
    state: front_end::State,
    cartridge: Cartridge,
    extra_finished: Vec<u64>,
    format: Format,
    content: Content,
    scenes: Scenes,
    missile_observations: crate::replay::intro_missiles::Expected,
    discovery_observations: crate::replay::discovery::Played,
    ended: Option<u64>,
    controller: Controller,
    queues: Option<Queues>,
    sounds: Vec<[u8; 3]>,
    video: Option<Box<Video>>,
}

/// The original cartridge after file selection, retained by the active flight and room.
#[derive(Clone)]
pub(super) struct LiveCartridge {
    pub(super) cartridge: Cartridge,
    pub(super) format: Format,
    selected: Option<Slot>,
    started: RunSnapshot,
}

impl LiveCartridge {
    fn new(cartridge: Cartridge, format: Format) -> Result<Self, Outcome> {
        let selected = cartridge.state.active;
        let started = cartridge
            .started()
            .cloned()
            .ok_or_else(|| data_failure(None, "Ceres flight requires the selected file"))?;
        Ok(Self {
            cartridge,
            format,
            selected,
            started,
        })
    }

    /// The save files at `cut`, in the frame of work `frame` the screen running reports.
    pub(super) fn observe(
        &mut self,
        record: &FrameRecord,
        cut: u64,
        frame: save_files::FrameOfWork,
    ) -> Result<(), Outcome> {
        self.cartridge
            .frame_end(&self.format, frame, super::finished(record))
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played cartridge {fault:?}"),
            })?;
        let entered = frame == save_files::FrameOfWork::Flight(save_files::FlightFrame::HandsOn);
        if entered {
            self.cartridge.state = super::flight::restored(
                &self.cartridge.state,
                cut,
                "Ceres arrival cartridge checkpoint",
            )?;
        }
        if self.cartridge.state.active != self.selected
            || self.cartridge.started() != Some(&self.started)
        {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.selected-file".into(),
            });
        }
        compare_battery(&self.cartridge, &self.format, record, cut)
    }
}

pub(super) fn compare_oam_dma(
    channel: DmaChannel,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if channel != crate::replay::landing_site::channel(record.ppu.dma[0]) {
        return Err(Outcome::Difference {
            cut,
            field: "video.dma[0]".into(),
        });
    }
    Ok(())
}

fn compare_battery(
    cartridge: &Cartridge,
    format: &Format,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    if cartridge.image(format).as_slice() != record.sram.as_ref() {
        return Err(Outcome::Difference {
            cut,
            field: "save-files.battery".into(),
        });
    }
    Ok(())
}

impl Run {
    fn begin(
        rom: &Path,
        power_on: &FrameRecord,
        rows: &Rows<'_>,
        row: &str,
    ) -> Result<Self, Outcome> {
        let scenes = Scenes::import(rom, Part::Opening)?;
        let battery = BatteryImage::new(power_on.sram.to_vec())
            .ok_or_else(|| data_failure(Some(0), "power-on platform battery"))?;
        let path = rom;
        let rom =
            Rom::new(std::fs::read(rom).map_err(|_| data_failure(None, "save format source"))?)
                .map_err(|_| data_failure(None, "checked save format source"))?;
        let format = import::save_files::load(rom.lorom())
            .map(Format)
            .map_err(|_| data_failure(None, "save format assets"))?;
        let cartridge = Cartridge::power_on(&format, &battery);
        Ok(Self {
            state: front_end::State::AT_POWER_ON,
            cartridge,
            extra_finished: rows.witnesses()?.front_end()?.extra_finished(row).to_vec(),
            format,
            content: Content {
                intro: scenes.content.clone(),
                actors: Some(front_end::ActorsContent {
                    room: crate::replay::intro_rooms::room_content(path, &rom)?.0,
                    rules: game::production::played::intro_rooms::ScopedRules {
                        movement: samus_movement::Rules::default(),
                        appearance: samus_appearance::Rules::VANILLA,
                    },
                    encounter: import::flashback::load(rom.lorom())
                        .map_err(|_| data_failure(None, "intro encounter art"))?,
                    discovery: Some(
                        game::production::played::discovery::Discovery::new(
                            import::discovery::load(rom.lorom())
                                .map_err(|_| data_failure(None, "intro discovery art"))?,
                        )
                        .map_err(|_| data_failure(None, "intro discovery scene"))?,
                    ),
                    missiles: game::production::played::intro_missiles::Content::new(
                        import::projectile::import_intro_missile(rom.lorom())
                            .map_err(|_| data_failure(None, "intro missile assets"))?,
                        crate::replay::weapons::Content::load(path)?.weapons,
                    )
                    .map_err(|_| data_failure(None, "intro missile content"))?,
                    pad: import::playback::import(rom.lorom())
                        .map_err(|_| data_failure(None, "intro recorded controls"))?,
                }),
            },
            scenes,
            missile_observations: crate::replay::intro_missiles::Expected::load(rom.lorom())?,
            discovery_observations: crate::replay::discovery::Played::default(),
            ended: None,
            controller: Controller::default(),
            queues: None,
            sounds: Vec::new(),
            video: Some(Box::new(Video {
                dma: [DmaChannel::AT_POWER_ON; DMA_CHANNELS],
                ..Video::default()
            })),
        })
    }

    /// Play the interval from `previous` to `record`, at `cut`, whose frame of work began after
    /// `began`, and compare the part that runs with the record.
    ///
    /// An upload's end outside the sound's load is bad data, and the game settles only on one,
    /// so a run that reaches the title found exactly one.
    fn step(
        &mut self,
        began: &FrameRecord,
        previous: &FrameRecord,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<(), Outcome> {
        let before = self.state.clone();
        // From the title on the uploads are the audio side's: the title's music data ends the
        // same way, at 354 in the any% movie.
        let ended = matches!(before, front_end::State::PowerOn(_)) && upload_ended(&record.apu_log);
        let loading = matches!(before, front_end::State::PowerOn(power_on) if power_on.model.stage == PowerOnStage::SoundLoading);
        if ended && !loading {
            return Err(data_failure(
                Some(cut),
                "power-on upload end outside the load",
            ));
        }
        let finished = super::finished(record);
        let pressed = screens::pressed(self.controller);
        let work = match before {
            front_end::State::PowerOn(_) => u16::from(finished),
            front_end::State::Screens(_) => screens::finished_frames(
                previous,
                record,
                finished,
                self.extra_finished.binary_search(&cut).is_ok(),
            )
            .map_err(|outcome| super::at(cut, outcome))?,
        };
        let frame = FrameInput {
            work: match work {
                0 => types::FrameEnd::NoneFinished,
                1 => types::FrameEnd::OneFinished(pressed),
                // The second frame read no latch of its own: the record holds none for the NMI
                // inside the interval.
                _ => types::FrameEnd::TwoFinished([pressed; 2]),
            },
            upload: if ended {
                DriverUpload::Ended
            } else {
                DriverUpload::Continuing
            },
        };
        let answers =
            Borrowed::read(began, previous, record).map_err(|outcome| super::at(cut, outcome))?;
        let was_started = self.cartridge.started().is_some();
        let sounds = self
            .state
            .step_with_cartridge(
                &mut self.cartridge,
                &self.format,
                &CartridgeFrame {
                    end: frame,
                    in_flight: pressed,
                    rules: &RULES,
                    content: &self.content,
                    platform: &answers,
                },
            )
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played frame {fault:?}"),
            })?;
        if matches!(before, front_end::State::PowerOn(_))
            && matches!(self.state, front_end::State::Screens(_))
        {
            let report =
                self.cartridge
                    .boot(&self.format)
                    .map_err(|fault| Outcome::Unsupported {
                        cut: Some(cut),
                        dependency: format!("cartridge startup {fault:?}"),
                    })?;
            if NUM_DEMO_SETS.read(&record.wram).ok() != Some(report.demos.sets()) {
                return Err(Outcome::Difference {
                    cut,
                    field: "save-files.demos".to_owned(),
                });
            }
        }
        self.compare_carried_hardware(record, cut)?;
        if !was_started {
            self.compare_working_profile(record, cut)?;
        }
        if ended {
            self.ended = Some(cut);
        }
        match (&before, self.state.clone()) {
            (front_end::State::PowerOn(before), front_end::State::PowerOn(after)) => {
                self.compare_power_on(before.model, after.model, record, finished, cut)
            }
            (_, front_end::State::Screens(after)) => {
                if self.queues.is_none() {
                    self.queues =
                        Some(Queues::read(previous).map_err(|outcome| super::at(cut, outcome))?);
                }
                self.sounds
                    .extend(sounds.into_iter().filter_map(screens::sound_code));
                self.compare_screens(&after, previous, record, finished, cut)
            }
            (front_end::State::Screens(_), front_end::State::PowerOn(_)) => {
                Err(data_failure(Some(cut), "played front end back at power-on"))
            }
        }
    }

    /// The started run's working profile, as the platform's live memory holds it.
    fn compare_working_profile(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let Some(run) = self.cartridge.started() else {
            return Ok(());
        };
        let profile = profile_bytes(&run.profile).map_err(unencodable(Some(cut)))?;
        if SAMUS_PROFILE.read(&record.wram).ok() != Some(&profile) {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.working-profile".to_owned(),
            });
        }
        Ok(())
    }

    fn compare_carried_hardware(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        compare_oam_dma(self.state.oam_dma(), record, cut)?;
        if matches!(self.state, front_end::State::Screens(_)) {
            compare_battery(&self.cartridge, &self.format, record, cut)?;
        }
        Ok(())
    }

    fn flight(
        &mut self,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<Option<super::flight::Continuation>, Outcome> {
        let front_end::State::Screens(screens) = &self.state else {
            return Ok(None);
        };
        let front_end::Screen::Intro(intro) = &screens.screen else {
            return Ok(None);
        };
        let Some(journey) = game::production::played::flight::Journey::after_intro(
            &intro.scene,
            screens.counts.before_room(),
        ) else {
            return Ok(None);
        };
        let room = intro
            .actors
            .rooms
            .as_ref()
            .ok_or_else(|| data_failure(None, "intro actor at flight entry"))?;
        let [_, _, _, cancel, select, _, _] =
            game::exact::save_files::control_words(intro.actors.buttons())
                .map_err(unencodable(Some(cut)))?;
        let (suit, grapple) = crate::replay::appearance::suit_and_grapple(&record.wram)?;
        let carry = super::start::Carried {
            // Residual: no production owner holds the blocks' screens before the first room, so
            // the record supplies them, their producer and timing unproved (world-blocks' gaps).
            screens: super::start::screens_before(&record.wram)?,
            play_time: self
                .cartridge
                .started()
                .ok_or_else(|| data_failure(None, "selected play time"))?
                .profile
                .play_time,
            language: intro.actors.entry.settings.language,
            health: room.actor.health,
            bindings: crate::replay::hud::Bindings::new(select, cancel),
            appearance: crate::replay::connected::AppearanceInputs {
                waiting: crate::replay::appearance::sounds_waiting(&record.wram)?,
                charge: samus_appearance::Charge::new(0)
                    .ok_or_else(|| data_failure(None, "intro actor charge"))?,
                suit,
                grapple,
            },
            enemy_staging: Some(screens.enemy_staging),
            camera_frame: crate::replay::connected::camera_frame(&record.wram, &record.wram)?,
            quake: world_quake::State {
                phase: world_quake::QuakePhase(0),
                shake: None,
            },
        };
        let mut continuation = super::intro::Departure {
            intro: intro.scene.clone(),
            frame: screens.counts.before_room(),
            controller: self.controller,
            carry,
        }
        .continue_flight(journey, cut)?;
        if let Some(mut video) = self.video.take() {
            video.dma[0] = self.state.oam_dma();
            continuation.video = Some(video);
        }
        Ok(Some(continuation))
    }

    fn continue_flight(
        self,
        continuation: super::flight::Continuation,
        rows: &mut Rows<'_>,
        rom: &Path,
        previous: FrameRecord,
        cuts: core::ops::RangeInclusive<u64>,
    ) -> Result<(u64, Stop), Outcome> {
        let live = LiveCartridge::new(self.cartridge, self.format)?;
        continuation.through(rows, rom, previous, cuts, Some(live))
    }

    /// The boot's fields at `cut`.
    fn compare_power_on(
        &self,
        before: PowerOnState,
        after: PowerOnState,
        record: &FrameRecord,
        finished: bool,
        cut: u64,
    ) -> Result<(), Outcome> {
        let compared = Compared::at(before, after, finished, self.ended, cut);
        let expected = compared.observations(&Fields::recorded(record)?);
        let actual = compared.observations(&Fields::played(after));
        differs(&expected, &actual, cut)
    }

    /// The screens' fields at `cut`, the movie's pad read for the next frame, and the sounds
    /// compared at finished cuts.
    fn compare_screens(
        &mut self,
        after: &front_end::Screens,
        previous: &FrameRecord,
        record: &FrameRecord,
        finished: bool,
        cut: u64,
    ) -> Result<(), Outcome> {
        self.controller = self.controller.read(record.pad.0, polled(record));
        // The movie's pad is the input; the game's own latch only checks its alignment.
        if polled(record)
            && (
                word(&record.wram, source::JOYPAD1_LASTKEYS)?,
                word(&record.wram, source::JOYPAD1_NEWKEYS)?,
            ) != (self.controller.held, self.controller.pressed)
        {
            return Err(data_failure(Some(cut), "played pad alignment"));
        }
        let discovery_selected = matches!(after.screen, front_end::Screen::Intro(_))
            && super::intro::delivery::discovery_selected(&record.wram)?;
        let asked = match (finished, &self.queues) {
            (true, Some(queues)) => {
                let mut played = std::mem::take(&mut self.sounds);
                played.sort_unstable();
                let expected = queues
                    .added(record, discovery_selected)
                    .map_err(|outcome| super::at(cut, outcome))?;
                self.queues =
                    Some(Queues::read(record).map_err(|outcome| super::at(cut, outcome))?);
                Some(Asked { expected, played })
            }
            (false, _) | (true, None) => None,
        };
        let mut pairs = screens::compared(record, after, finished, asked)
            .map_err(|outcome| super::at(cut, outcome))?;
        if let front_end::Screen::Intro(intro) = &after.screen {
            let scene = self.compare_intro(intro, after.counts, previous, record, finished, cut)?;
            pairs.expected.extend(scene.expected);
            pairs.actual.extend(scene.actual);
        }
        differs(&pairs.expected, &pairs.actual, cut)
    }
    fn compare_intro(
        &mut self,
        intro: &front_end::PlayingIntro,
        counts: game::production::played::frame::Counts,
        previous: &FrameRecord,
        record: &FrameRecord,
        finished: bool,
        cut: u64,
    ) -> Result<screens::Pairs, Outcome> {
        use game::production::played::intro_rooms as rooms;
        use types::intro::FightVisibility;

        let mut pairs = screens::Pairs::default();
        let discovery_selected = super::intro::delivery::discovery_selected(&record.wram)?;
        let (expected, actual) = self
            .scenes
            .compared(record, &intro.scene)
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let fight_visible =
            intro.scene.intro.fight == FightVisibility::InFront
                || intro.actors.rooms.as_ref().is_some_and(|room| {
                    room.pending() && room.active() == Some(rooms::Start::Fight)
                });
        let room = intro
            .actors
            .rooms
            .as_ref()
            .and_then(rooms::State::active)
            .filter(|kind| match kind {
                rooms::Start::Fight => fight_visible,
                rooms::Start::Discovery => intro.actors.discovery.as_ref().is_some_and(|room| {
                    room.encounter().order != types::discovery::DiscoveryOrder::Hidden
                }),
            });
        let content = self
            .content
            .actors
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "power-on intro room content"))?;
        let shown = crate::replay::intro_rooms::fight_shown(&record.wram)?;
        let (expected, actual) = crate::replay::intro_rooms::populated(
            room,
            &content.room.rooms,
            &record.wram,
            shown,
            discovery_selected,
        )?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let encounter = intro
            .actors
            .battle
            .as_ref()
            .filter(|_| fight_visible)
            .map(|battle| &battle.encounter);
        let (expected, actual) = crate::replay::flashback::played_state(
            record,
            shown && !discovery_selected,
            encounter,
        )?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let (expected, actual) =
            crate::replay::intro_rooms::opening_fields(&intro.actors, &record.wram)?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let (expected, actual) = self
            .discovery_observations
            .compared(
                previous,
                record,
                intro
                    .actors
                    .discovery
                    .as_ref()
                    .map(front_end::DiscoveryRoom::encounter),
                finished,
            )
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        self.compare_weapons(intro, counts, record, finished, cut, &mut pairs)?;
        Ok(pairs)
    }

    /// The battle's random number and weapons with their supplies and draws, and before the
    /// fight her shots as she is made.
    fn compare_weapons(
        &self,
        intro: &front_end::PlayingIntro,
        counts: game::production::played::frame::Counts,
        record: &FrameRecord,
        finished: bool,
        cut: u64,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        if let Some(battle) = &intro.actors.battle {
            if !finished && intro_timing(record)? != front_end::IntroTiming::Unspecified {
                pairs.expected.push(Observation::quantity(
                    "front-end.random",
                    i64::from(word(&record.wram, source::RANDOM_NUMBER)?),
                ));
                pairs.actual.push(Observation::quantity(
                    "front-end.random",
                    i64::from(counts.random.number.0),
                ));
            }
            let room = intro
                .actors
                .rooms
                .as_ref()
                .ok_or_else(|| data_failure(Some(cut), "played battle room"))?;
            let (expected, actual) = self.missile_observations.played(
                record,
                &room.actor.shots,
                battle.supplies(&room.actor, &intro.actors.entry),
                finished.then_some(&battle.weapon_draws),
            )?;
            pairs.expected.extend(expected);
            pairs.actual.extend(actual);
        } else if intro.actors.discovery.is_none()
            && let Some(room) = &intro.actors.rooms
        {
            let (expected, actual) = self.missile_observations.made(record, &room.actor.shots)?;
            pairs.expected.extend(expected);
            pairs.actual.extend(actual);
        }
        Ok(())
    }
}

/// The interrupted call and its saved return sites identify how far work ran without
/// reading any scene, actor, weapon or encounter quantities.
pub(super) fn intro_timing(record: &FrameRecord) -> Result<front_end::IntroTiming, Outcome> {
    use front_end::IntroTiming;
    use oracle_record::{Cut, Nmi, NmiKind};
    let Cut::NmiReturn(Nmi {
        kind: NmiKind::Overrun,
        interrupted_pc,
        ..
    }) = record.cut
    else {
        return Ok(IntroTiming::Unspecified);
    };
    let stack = usize::from(record.cpu.s);
    let at = |offset: usize| {
        stack
            .checked_add(offset)
            .and_then(|index| record.wram.get(index..))
    };
    let near = |offset| {
        at(offset)
            .and_then(|src| src.first_chunk::<2>())
            .map(|word| u16::from_le_bytes(*word))
    };
    let far = |offset| {
        at(offset)
            .and_then(|src| src.first_chunk::<3>())
            .map(|&[a, b, c]| u32::from_le_bytes([a, b, c, 0]))
    };
    let stage = |inner: usize, caller| {
        near(inner) == Some(caller)
            && near(inner.saturating_add(2)) == Some(0xa366)
            && far(inner.saturating_add(6)) == Some(0x0082_8b11)
            && near(inner.saturating_add(9)) == Some(0x896d)
    };
    let timing = match interrupted_pc {
        0x0080_8a37 | 0x0080_8985 if far(2) == Some(0x0082_8975) => IntroTiming::FinalisingSprites,
        0x008b_8cf1 if stage(2, 0xb072) => IntroTiming::SettingUpDiscovery,
        0x008b_8d09 if stage(2, 0xb072) => IntroTiming::SettingUpFight,
        0x008b_a876 if stage(6, 0xb2be) => IntroTiming::ClearingText,
        0x008b_8d1e if stage(2, 0xb3e5) => IntroTiming::PreparingReturn,
        _ => return Ok(IntroTiming::Unspecified),
    };
    if interrupted_pc != u32::from(record.cpu.k) << 16 | u32::from(record.cpu.pc) {
        return Err(data_failure(None, "intro interrupted instruction"));
    }
    Ok(timing)
}

/// The first difference between the record's fields and the played ones.
fn differs(expected: &[Observation], actual: &[Observation], cut: u64) -> Result<(), Outcome> {
    compare(expected, actual).map_err(|fault| match fault {
        CompareFault::Difference(field) => Outcome::Difference { cut, field },
        CompareFault::EmptyExpected
        | CompareFault::DuplicateField(_)
        | CompareFault::MissingActual(_) => data_failure(Some(cut), "played comparison schema"),
    })
}

/// Borrowed from audio: the CPU sent the upload's end in the interval, a write of 0 to the size
/// port right after the driver's entry was written to the entry ports.
fn upload_ended(log: &[ApuAccess]) -> bool {
    let writes: Vec<&ApuAccess> = log
        .iter()
        .filter(|access| access.kind == ApuAccessKind::CpuWrite)
        .collect();
    writes.windows(2).any(|pair| {
        matches!(pair, [entry, size] if ENTRY_PORTS.contains(&entry.port)
            && size.port == SIZE_PORT
            && size.value == 0)
    })
}

/// Which of the boot's fields a cut compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Compared {
    /// The screen: only whether it is blank, or blank or lit with its level.
    screen: Screen,
    finished_frames: bool,
    hold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Blank,
    Whole,
}

impl Compared {
    fn at(
        before: PowerOnState,
        after: PowerOnState,
        finished: bool,
        ended: Option<u64>,
        cut: u64,
    ) -> Self {
        let quiet =
            before.stage == PowerOnStage::BeforeLogo && after.stage == PowerOnStage::BeforeLogo;
        // Before the load the count is compared at finished cuts only, because until the clear in
        // cut 4's interval it is still the emulator's power-on fill, and no frame finishes before
        // the logo. Every cut of the fades in the record is finished, so no other cut is lost.
        let finished_frames = match after.stage {
            PowerOnStage::Settling => {
                ended.is_some_and(|ended| cut.saturating_sub(ended) >= CLEARING)
            }
            PowerOnStage::SoundLoading => true,
            PowerOnStage::BeforeLogo
            | PowerOnStage::Brightening
            | PowerOnStage::Held(_)
            | PowerOnStage::Dimming => finished,
        };
        Self {
            screen: if quiet { Screen::Blank } else { Screen::Whole },
            finished_frames,
            hold: matches!(
                (before.stage, after.stage),
                (PowerOnStage::Held(_), PowerOnStage::Held(_))
            ),
        }
    }

    fn observations(self, fields: &Fields) -> Vec<Observation> {
        let mut observed = vec![match self.screen {
            Screen::Blank => {
                Observation::quantity("power-on.blank", i64::from(fields.screen & BLANK))
            }
            Screen::Whole => Observation::quantity(
                "power-on.screen",
                i64::from(fields.screen & (BLANK | LEVEL)),
            ),
        }];
        if self.finished_frames {
            observed.push(Observation::quantity(
                "power-on.finished-frames",
                i64::from(fields.finished_frames),
            ));
        }
        // A State outside the hold has no frames left to compare: its actual is missing, a schema
        // fault rather than a made-up value.
        if let (true, Some(hold)) = (self.hold, fields.hold) {
            observed.push(Observation::quantity("power-on.hold", i64::from(hold)));
        }
        observed
    }
}

/// The screen as the display register holds it, from the registers game's encoder writes.
pub(super) fn display(light: ScreenLight) -> u8 {
    let mut registers = Registers::default();
    game::exact::light::write(&mut registers, light);
    (if registers.forced_blank { BLANK } else { 0 }) | registers.brightness.0
}

/// The boot's fields, the screen as the display register holds it.
struct Fields {
    screen: u8,
    finished_frames: u16,
    /// The hold's frames left; none outside the hold.
    hold: Option<u16>,
}

impl Fields {
    fn recorded(record: &FrameRecord) -> Result<Self, Outcome> {
        Ok(Self {
            screen: record.ppu.inidisp,
            finished_frames: word(&record.wram, source::NMI_FRAME_COUNTER_WORD)?,
            hold: Some(word(&record.wram, HOLD_LEFT)?),
        })
    }

    fn played(state: PowerOnState) -> Self {
        Self {
            screen: display(state.screen),
            finished_frames: state.frames.0,
            hold: match state.stage {
                PowerOnStage::Held(left) => Some(left.0),
                PowerOnStage::BeforeLogo
                | PowerOnStage::Brightening
                | PowerOnStage::Dimming
                | PowerOnStage::SoundLoading
                | PowerOnStage::Settling => None,
            },
        }
    }
}

#[cfg(test)]
mod tests;
