use super::intro::{Part, Scenes};
use super::lag_schedule::ModelWork;
use super::platform::{Controller, polled};
use super::screens::{self, Asked, Borrowed, Queues};
use super::{Report, Stop, rows::Rows, word};
use crate::replay::compare::{CompareFault, Observation, compare};
use crate::replay::{data_failure, result::Outcome, unencodable};
use crate::source;
use crate::source::{NUM_DEMO_SETS, SAMUS_PROFILE};
use ::save_files::{BatteryImage, RunSnapshot};
use front_end::{Cartridge, CheckpointContent, Content, Continuation, FrameInput, Rules};
use game::exact::save_files::{Format, profile_bytes};
use game::production::FrontEndAdmission;
use game::production::played::{
    discovery::CutEnd, flight::Journey, frame::State as FrameClock, front_end,
};
use game::state::video::{DMA_CHANNELS, DmaChannel, Registers, Video};
use oracle_record::{ApuAccess, ApuAccessKind, FrameRecord};
use render::light::ScreenLight;
use scenes::boot::{DriverUpload, PowerOnStage, PowerOnState};
use std::{ops::RangeInclusive, path::Path};
use types::file_select::Slot;

const HOLD_LEFT: source::WramWord = source::WramWord {
    name: "LOGO_TIMER",
    offset: 0x0DE2,
};

const BLANK: u8 = 0x80;
const LEVEL: u8 = 0x0F;

const CLEARING: u64 = 3;

const ENTRY_PORTS: [u8; 2] = [2, 3];
const SIZE_PORT: u8 = 1;

const RULES: Rules = Rules::REFERENCE;

pub(crate) const BORROWED: &[&str] = &[
    "lag: whether each cut's frame of work finished, a vblank without NMI as not finished",
    "the boot's driver upload ended in the frame (CPU and audio timing until T1), from the interval's APU port writes: looked for at every cut, and an end outside the sound's load is bad data",
    "lag from the title on: how many frames of work finished in the interval, from the cut kind and the indexed extra requested NMI inside an interval; the total interrupt count must cover the work",
    "the random number as the game settles (shared-random's seeding of the boot), read from the record as the title begins",
    "audio from the intro on: whether a track waits and the sound count read by Samus at the start of her playable turn",
    "Intro work, room advance and picture publication opportunities from the indexed cut declarations",
    "the initial platform battery; its startup scan finishes when the boot hands over to the title",
    "flight and Ceres: NMI work boundaries, audio queue replies, room setup readiness and passage fetch timing",
    "lag: completed shaft background work during the interrupted contents fetch",
    "room passages: the random number at frame start; escape countdown initiation until the boss owns the start",
    "shaft departure: vblank end, staged save and publication timing",
    "station and flight: T1 work completion and post-service music queue reply",
    "Landing Site: accepted and selected bytes during direct DMA",
];

pub(crate) const MASKED: &[&str] = &[
    "room tiles, sprite pixels, non-weapon sprite attributes and layer mirrors (E1, E2, E3 and E4)",
    "partly written palette, text and sprite shadow buffers inside an interrupted stage or drawing pass (T1)",
    "the unproduced retained tail of room memory and the opening palette transfers (T1)",
    "flight sprites, station lettering, layer mirrors and preparation transfers outside the current rendering checks",
    "the random number at lag cuts during flight (T1)",
    "departure cinematics: in-progress setup transfers, flash scanline composition and retained HDMA channels 2 and 3",
];

pub(crate) fn play(
    rows: &mut Rows<'_>,
    rom: &Path,
    row: &str,
    cuts: RangeInclusive<u64>,
) -> Result<Report, Outcome> {
    let (start, end) = cuts.into_inner();
    let report = |held, stop| Report {
        row: row.to_owned(),
        start,
        held,
        stop,
        seed_held: &[],
        borrowed: BORROWED,
        masked: MASKED,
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
    let mut previous_mode = front_end::Mode::PowerOn;
    let mut began = previous.clone();
    for cut in 1..=end {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "played rows join"));
        }
        let boundary = run.boundary();
        let observed = ObservedCut::new(&previous, &current, cut);
        let (owner, journey, work) = match run.step(&began, observed, rows.checkpoint_before(cut)) {
            Ok(output) => output,
            Err(outcome) => return Ok(report(held, Stop::At(outcome))),
        };
        rows.lag_work(cut, &current, work);
        let expected = screens::expected_mode(&current.wram, previous_mode)
            .map_err(|outcome| super::at(cut, outcome))?;
        if expected != owner {
            return Ok(report(
                held,
                Stop::At(Outcome::Difference {
                    cut,
                    field: "game-mode.active".into(),
                }),
            ));
        }
        rows.checked_checkpoint(cut.saturating_sub(1))?;
        if (!rows.proving_checkpoints() && (owner != previous_mode || run.boundary() != boundary))
            || (rows.proving_checkpoints() && journey.is_some())
        {
            run.restore(cut)?;
        }
        previous_mode = expected;
        held = held.saturating_add(1);
        if cut < end
            && let Some(journey) = journey
        {
            let (continuation, live) = run.into_flight(&journey, &current, cut)?;
            let (more, stop) = super::flight::through(
                continuation,
                rows,
                rom,
                super::flight::ContinueCuts {
                    previous: current,
                    cuts: cut.saturating_add(1)..=end,
                    cartridge: Some(live),
                },
            )?;
            return Ok(report(held.saturating_add(more), stop));
        }
        if observed.finished() {
            began = current.clone();
        }
        previous = current;
    }
    Ok(report(held, Stop::End))
}

#[derive(Clone, Copy)]
struct ObservedCut<'a> {
    previous: &'a FrameRecord,
    record: &'a FrameRecord,
    cut: u64,
    ending: CutEnd,
}

impl<'a> ObservedCut<'a> {
    const fn new(previous: &'a FrameRecord, record: &'a FrameRecord, cut: u64) -> Self {
        let ending = if super::finished(record) {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        };
        Self {
            previous,
            record,
            cut,
            ending,
        }
    }

    const fn finished(self) -> bool {
        matches!(self.ending, CutEnd::Finished)
    }
}

#[derive(Clone, Copy)]
struct IntroFrame<'a> {
    intro: &'a front_end::PlayingIntro,
    counts: FrameClock,
}

struct Run {
    owners: Continuation,
    cartridge: Box<Cartridge>,
    frame: Option<FrameClock>,
    video: Box<Video>,
    extra_finished: Vec<u64>,
    intro_permissions: super::witnesses::IntroPermissions,
    row: String,
    admitted: FrontEndAdmission,
    scenes: Scenes,
    missile_observations: crate::replay::intro_missiles::Expected,
    discovery_observations: crate::replay::discovery::Played,
    ended: Option<u64>,
    controller: Controller,
    queues: Option<Queues>,
    sounds: Vec<[u8; 3]>,
}

#[derive(Clone)]
pub(crate) struct LiveCartridge {
    pub(crate) cartridge: Cartridge,
    pub(crate) format: Format,
    pub(crate) witness: CartridgeWitness,
}

#[derive(Clone)]
pub(crate) struct CartridgeWitness {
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
            witness: CartridgeWitness { selected, started },
        })
    }
}

impl CartridgeWitness {
    pub(crate) fn compare(
        &self,
        (cartridge, format): (&Cartridge, &Format),
        (record, cut): (&FrameRecord, u64),
    ) -> Result<(), Outcome> {
        if cartridge.state.active != self.selected || cartridge.started() != Some(&self.started) {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.selected-file".into(),
            });
        }
        compare_battery(cartridge, format, record, cut)
    }
}

pub(crate) fn compare_oam_dma(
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Boundary {
    Boot(PowerOnStage),
    Menu,
    Intro(
        std::mem::Discriminant<scenes::intro::state::IntroStage>,
        bool,
    ),
}

impl Run {
    fn boundary(&self) -> Boundary {
        match &self.owners.state {
            front_end::State::PowerOn(boot) => Boundary::Boot(boot.model.stage),
            front_end::State::Screens(front_end::Screens {
                screen: front_end::Screen::Intro(intro),
                ..
            }) => Boundary::Intro(
                std::mem::discriminant(&intro.scene.intro.stage),
                intro.has_pending(),
            ),
            front_end::State::Screens(_) => Boundary::Menu,
        }
    }

    fn decoded(&self, cut: u64) -> Result<game::production::FrontEndSnapshot, Outcome> {
        let saved = self
            .admitted
            .save(&self.owners, (&self.video, &self.cartridge, self.frame))
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        let (owners, video, cartridge, frame) = self
            .admitted
            .restore(&saved)
            .map_err(|_| Outcome::CheckpointFailure { cut })?;
        if owners != self.owners
            || video != self.video
            || cartridge != self.cartridge
            || frame != self.frame
        {
            return Err(Outcome::CheckpointFailure { cut });
        }
        Ok((owners, video, cartridge, frame))
    }

    fn restore(&mut self, cut: u64) -> Result<(), Outcome> {
        (self.owners, self.video, self.cartridge, self.frame) = self.decoded(cut)?;
        #[cfg(test)]
        super::tests::diagnostic(format_args!("FRONT END CHECKPOINT {cut}"));
        Ok(())
    }

    #[cfg(test)]
    fn fork(&self, cut: u64) -> Result<Self, Outcome> {
        let (owners, video, cartridge, frame) = self.decoded(cut)?;
        Ok(Self {
            owners,
            video,
            cartridge,
            frame,
            extra_finished: self.extra_finished.clone(),
            intro_permissions: self.intro_permissions.clone(),
            row: self.row.clone(),
            admitted: self.admitted.clone(),
            scenes: self.scenes.clone(),
            missile_observations: self.missile_observations.clone(),
            discovery_observations: self.discovery_observations.clone(),
            ended: self.ended,
            controller: self.controller,
            queues: self.queues.clone(),
            sounds: self.sounds.clone(),
        })
    }

    fn begin(
        rom: &Path,
        power_on: &FrameRecord,
        rows: &Rows<'_>,
        row: &str,
    ) -> Result<Self, Outcome> {
        let battery = BatteryImage::new(power_on.sram.to_vec())
            .ok_or_else(|| data_failure(Some(0), "power-on platform battery"))?;
        let path = rom;
        let rom = crate::replay::cartridge::open(path)?;
        let assets = crate::replay::cartridge::from_rom(&rom)?;
        let scenes = Scenes::from_rom(&rom, Part::Opening)?;
        let format = Format(assets.save.clone());
        let cartridge = Cartridge::power_on(&format, &battery);
        let admitted = FrontEndAdmission::new(
            CheckpointContent {
                format,
                scenes: Content {
                    intro: scenes.content.clone(),
                    actors: Some(front_end::ActorsContent {
                        room: crate::replay::intro_rooms::room_content(path, &rom)?.0,
                        rules: game::production::played::intro_rooms::ScopedRules {
                            movement: player::movement::MovementRules::default(),
                            appearance: player::appearance::AppearanceRules::VANILLA,
                        },
                        encounter: assets.scenes.flashback.clone(),
                        discovery: Some(
                            game::production::played::discovery::Discovery::new(
                                assets.scenes.discovery.clone(),
                            )
                            .map_err(|_| data_failure(None, "intro discovery scene"))?,
                        ),
                        missiles: game::production::played::intro_missiles::Content::new(
                            assets.intro_missile.clone(),
                            game::weapons_projectiles_bridge::PowerContent::new(
                                assets.projectiles.clone(),
                            )
                            .map_err(|_| data_failure(None, "ordinary weapon content"))?,
                        )
                        .map_err(|_| data_failure(None, "intro missile content"))?,
                        pad: assets.scenes.demo.into(),
                    }),
                },
            },
            RULES,
        )
        .map_err(|fault| data_failure(Some(0), &crate::replay::failure_text(&fault)))?;
        Ok(Self {
            owners: Continuation {
                state: front_end::State::AT_POWER_ON,
            },
            cartridge: Box::new(cartridge),
            frame: None,
            video: Box::new(game::exact::encode::dma::with_snapshot(
                Video::default(),
                [DmaChannel::AT_POWER_ON; DMA_CHANNELS],
            )),
            extra_finished: rows.extra_finished(row)?,
            intro_permissions: rows.witnesses()?.front_end()?.intro_permissions().clone(),
            row: row.to_owned(),
            admitted,
            scenes,
            missile_observations: crate::replay::intro_missiles::Expected::load(rom.lorom())?,
            discovery_observations: crate::replay::discovery::Played::default(),
            ended: None,
            controller: Controller::default(),
            queues: None,
            sounds: Vec::new(),
        })
    }

    fn step(
        &mut self,
        began: &FrameRecord,
        observed: ObservedCut<'_>,
        checkpoint: Option<u64>,
    ) -> Result<(front_end::Mode, Option<flow::modes::HandOn<()>>, ModelWork), Outcome> {
        let ObservedCut {
            previous,
            record,
            cut,
            ..
        } = observed;
        let before = self.owners.state.clone();
        let ended = matches!(before, front_end::State::PowerOn(_)) && upload_ended(&record.apu_log);
        let loading = matches!(before, front_end::State::PowerOn(power_on) if power_on.model.stage == PowerOnStage::SoundLoading);
        if ended && !loading {
            return Err(data_failure(
                Some(cut),
                "power-on upload end outside the load",
            ));
        }
        let finished = observed.finished();
        let pressed = screens::pressed(self.controller);
        let work = match before {
            front_end::State::PowerOn(_) => u16::from(finished),
            front_end::State::Screens(_) => screens::finished_frames(
                previous,
                record,
                if self.extra_finished.binary_search(&cut).is_ok() {
                    screens::Completion::Extra
                } else {
                    screens::Completion::Native
                },
            )
            .map_err(|outcome| super::at(cut, outcome))?,
        };
        let frame = FrameInput {
            work: match work {
                0 => scenes::menu::FrameEnd::NoneFinished,
                1 => scenes::menu::FrameEnd::OneFinished(pressed),
                _ => scenes::menu::FrameEnd::TwoFinished([pressed; 2]),
            },
            upload: if ended {
                DriverUpload::Ended
            } else {
                DriverUpload::Continuing
            },
        };
        let declarations = self.intro_permissions.declarations(cut);
        let timing = if self.intro_permissions.covers(&self.row, cut)
            && (!finished || !declarations.is_empty())
        {
            Some(
                declarations
                    .into_iter()
                    .map(super::witnesses::IntroPermission::permissions)
                    .collect(),
            )
        } else {
            None
        };
        let answers =
            Borrowed::read(began, previous, timing).map_err(|outcome| super::at(cut, outcome))?;
        let was_started = self.cartridge.started().is_some();
        let report = self.advance(
            front_end::Cut {
                end: frame,
                in_flight: pressed,
                platform: &answers,
            },
            observed,
            checkpoint,
        )?;
        self.compare_intro_publication(&report, observed)?;
        let work = ModelWork::FrontEnd {
            turns_finished: work,
            sound_requests: report.sounds.len(),
        };
        self.compare_carried_hardware(record, cut)?;
        if !was_started {
            self.compare_working_profile(record, cut)?;
        }
        if ended {
            self.ended = Some(cut);
        }
        match (&before, self.owners.state.clone()) {
            (front_end::State::PowerOn(before), front_end::State::PowerOn(after)) => {
                self.compare_power_on(before.model, after.model, observed)
            }
            (_, front_end::State::Screens(after)) => {
                self.admit_queues(observed)?;
                self.sounds
                    .extend(report.sounds.into_iter().filter_map(screens::sound_code));
                self.compare_screens(&after, observed)
            }
            (front_end::State::Screens(_), front_end::State::PowerOn(_)) => {
                Err(data_failure(Some(cut), "played front end back at power-on"))
            }
        }?;
        Ok((report.mode, report.ceres_flight, work))
    }

    fn advance(
        &mut self,
        input: front_end::Cut<'_>,
        observed: ObservedCut<'_>,
        checkpoint: Option<u64>,
    ) -> Result<front_end::FrameReport, Outcome> {
        let cut = observed.cut;
        let mut decoded = checkpoint.map(|prior| self.decoded(prior)).transpose()?;
        let report = self
            .admitted
            .advance(
                (
                    &mut self.owners,
                    &mut self.video,
                    &mut self.cartridge,
                    &mut self.frame,
                ),
                input,
            )
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played frame {}", crate::replay::failure_text(&fault)),
            })?;
        if let Some((owners, video, cartridge, frame)) = &mut decoded
            && self
                .admitted
                .advance((owners, video, cartridge, frame), input)
                .as_ref()
                != Ok(&report)
        {
            return Err(Outcome::CheckpointFailure { cut });
        }
        if let Some(boot) = &report.cartridge_boot
            && NUM_DEMO_SETS.read(&observed.record.wram).ok() != Some(boot.demos.sets())
        {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.demos".to_owned(),
            });
        }
        if let Some((owners, video, cartridge, frame)) = decoded
            && (owners != self.owners
                || video != self.video
                || cartridge != self.cartridge
                || frame != self.frame)
        {
            return Err(Outcome::CheckpointFailure { cut });
        }
        Ok(report)
    }

    fn admit_queues(&mut self, observed: ObservedCut<'_>) -> Result<(), Outcome> {
        if self.queues.is_some() {
            return Ok(());
        }
        self.queues = Some(
            Queues::read(observed.previous).map_err(|outcome| super::at(observed.cut, outcome))?,
        );
        Ok(())
    }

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
        compare_oam_dma(self.video.dma()[0], record, cut)?;
        if matches!(self.owners.state, front_end::State::Screens(_)) {
            compare_battery(&self.cartridge, &self.admitted.format, record, cut)?;
        }
        Ok(())
    }

    fn into_flight(
        self,
        handoff: &flow::modes::HandOn<()>,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<(super::flight::Continuation, LiveCartridge), Outcome> {
        let front_end::State::Screens(screens) = &self.owners.state else {
            return Err(data_failure(
                Some(cut),
                "flight hand-on outside the screens",
            ));
        };
        let front_end::Screen::Intro(intro) = &screens.screen else {
            return Err(data_failure(Some(cut), "flight hand-on outside the intro"));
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
            game: game::production::flight_admission::ArrivalCarry {
                screens: super::start::screens_before(&record.wram)?,
                play_time: self
                    .cartridge
                    .started()
                    .ok_or_else(|| data_failure(None, "selected play time"))?
                    .profile
                    .play_time,
                language: intro.actors.entry.settings.language,
                health: room.actor.health,
                enemy_staging: Some(screens.enemy_staging),
                quake: effects::quake::State {
                    phase: effects::quake::QuakePhase(0),
                    shake: None,
                },
            },
            input: super::start::ArrivalInputs {
                bindings: crate::replay::hud::Bindings::new(select, cancel),
                appearance: crate::replay::ordinary::AppearanceInputs {
                    waiting: crate::replay::appearance::sounds_waiting(&record.wram)?,
                    charge: player::appearance::Charge::new(0)
                        .ok_or_else(|| data_failure(None, "intro actor charge"))?,
                    suit,
                    grapple,
                },
                camera_frame: crate::replay::ordinary::camera_frame(&record.wram, &record.wram)?,
            },
        };
        if handoff.owner != front_end::Mode::FlightToCeres {
            return Err(Outcome::CheckpointFailure { cut });
        }
        let journey =
            Journey::after_intro(&intro.scene).ok_or(Outcome::CheckpointFailure { cut })?;
        let live = LiveCartridge::new(*self.cartridge, self.admitted.format.clone())?;
        Ok((
            super::flight::Continuation {
                journey,
                frame: self.frame.ok_or(Outcome::CheckpointFailure { cut })?,
                controller: self.controller,
                carry,
                video: Some(self.video),
            },
            live,
        ))
    }

    fn compare_power_on(
        &self,
        before: PowerOnState,
        after: PowerOnState,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        let ObservedCut {
            record,
            cut,
            ending,
            ..
        } = observed;
        let timing = UploadTiming::at(ending, self.ended, cut);
        let compared = Compared::at(before, after, timing);
        let expected = compared.observations(&Fields::recorded(record)?);
        let actual = compared.observations(&Fields::played(after));
        differs(&expected, &actual, cut)
    }

    fn compare_intro_publication(
        &self,
        report: &front_end::FrameReport,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        if !self.intro_permissions.covers(&self.row, observed.cut) {
            return Ok(());
        }
        let Some(expected) = intro_picture_boundary(observed.cut) else {
            return Ok(());
        };
        let video_moved = observed.previous.cgram != observed.record.cgram
            || observed.previous.oam != observed.record.oam;
        if video_moved != expected || report.intro_picture.is_some() != expected {
            return Err(Outcome::Difference {
                cut: observed.cut,
                field: "front-end.intro-picture-publication".into(),
            });
        }
        Ok(())
    }

    fn compare_screens(
        &mut self,
        after: &front_end::Screens,
        observed: ObservedCut<'_>,
    ) -> Result<(), Outcome> {
        let ObservedCut { record, cut, .. } = observed;
        let finished = observed.finished();
        self.controller = self.controller.read(record);
        if polled(record)
            && (
                word(&record.wram, source::JOYPAD1_LASTKEYS)?,
                word(&record.wram, source::JOYPAD1_NEWKEYS)?,
            ) != (self.controller.held, self.controller.pressed)
        {
            return Err(data_failure(Some(cut), "played pad alignment"));
        }
        let sound_queues = if matches!(after.screen, front_end::Screen::Intro(_))
            && super::intro::delivery::discovery_selected(&record.wram)?
        {
            screens::SoundQueues::Discovery
        } else {
            screens::SoundQueues::Common
        };
        let asked = match (finished, &self.queues) {
            (true, Some(queues)) => {
                let mut played = std::mem::take(&mut self.sounds);
                played.sort_unstable();
                let expected = queues
                    .added(record, sound_queues)
                    .map_err(|outcome| super::at(cut, outcome))?;
                self.queues =
                    Some(Queues::read(record).map_err(|outcome| super::at(cut, outcome))?);
                Some(Asked { expected, played })
            }
            (false, _) | (true, None) => None,
        };
        let frame = self.frame.ok_or(Outcome::CheckpointFailure { cut })?;
        let mut pairs = screens::compared(record, (after, frame), asked)
            .map_err(|outcome| super::at(cut, outcome))?;
        if let front_end::Screen::Intro(intro) = &after.screen {
            let scene = self.compare_intro(
                IntroFrame {
                    intro,
                    counts: frame,
                },
                observed,
            )?;
            pairs.expected.extend(scene.expected);
            pairs.actual.extend(scene.actual);
        }
        differs(&pairs.expected, &pairs.actual, cut)
    }
    fn compare_intro_random(
        &self,
        observed: ObservedCut<'_>,
        counts: FrameClock,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        if self.intro_permissions.covers(&self.row, observed.cut)
            && intro_draw_boundary(observed.cut)
        {
            pairs.expected.push(Observation::quantity(
                "front-end.random",
                i64::from(word(&observed.record.wram, source::RANDOM_NUMBER)?),
            ));
            pairs.actual.push(Observation::quantity(
                "front-end.random",
                i64::from(counts.random.number.0),
            ));
        }
        Ok(())
    }

    fn compare_intro(
        &mut self,
        intro_frame: IntroFrame<'_>,
        observed: ObservedCut<'_>,
    ) -> Result<screens::Pairs, Outcome> {
        use game::production::played::intro_rooms as rooms;
        use scenes::intro::state::FightVisibility;

        let ObservedCut {
            previous,
            record,
            cut,
            ending,
        } = observed;
        let mut pairs = screens::Pairs::default();
        self.compare_intro_random(observed, intro_frame.counts, &mut pairs)?;
        let discovery_selected = super::intro::delivery::discovery_selected(&record.wram)?;
        let (expected, actual) = self
            .scenes
            .compared(record, &intro_frame.intro.scene)
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        compare_intro_flashback_palette(record, &intro_frame.intro.scene.colours, &mut pairs)?;
        let fight_visible = intro_frame.intro.scene.intro.fight == FightVisibility::InFront
            || matches!(&intro_frame.intro.actors.rooms, Some(room) if room.pending() && room.active() == Some(rooms::Start::Fight));
        let room = intro_frame
            .intro
            .actors
            .rooms
            .as_ref()
            .and_then(rooms::State::active)
            .filter(|kind| match kind {
                rooms::Start::Fight => fight_visible,
                rooms::Start::Discovery => matches!(&intro_frame.intro.actors.discovery, Some(room)
                    if room.encounter().order != scenes::discovery::state::DiscoveryOrder::Hidden),
            });
        let content = self
            .admitted
            .scenes
            .actors
            .as_ref()
            .ok_or_else(|| data_failure(Some(cut), "power-on intro room content"))?;
        let shown = crate::replay::intro_rooms::fight_shown(&record.wram)?;
        let (expected, actual) = crate::replay::intro_rooms::populated(
            room,
            &content.room.rooms,
            &record.wram,
            if !shown {
                None
            } else if discovery_selected {
                Some(rooms::Start::Discovery)
            } else {
                Some(rooms::Start::Fight)
            },
        )?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let encounter = intro_frame
            .intro
            .actors
            .battle
            .as_ref()
            .filter(|_| fight_visible)
            .map(|battle| &battle.encounter);
        let fight = if shown && !discovery_selected {
            FightVisibility::InFront
        } else {
            FightVisibility::Hidden
        };
        let (expected, actual) = crate::replay::flashback::played_state(record, fight, encounter)?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let (expected, actual) =
            crate::replay::intro_rooms::opening_fields(&intro_frame.intro.actors, &record.wram)?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        let (expected, actual) = self
            .discovery_observations
            .compared(
                crate::replay::discovery::NativeCut {
                    previous,
                    current: record,
                },
                (
                    intro_frame
                        .intro
                        .actors
                        .discovery
                        .as_ref()
                        .map(front_end::DiscoveryRoom::encounter),
                    self.admitted
                        .scenes
                        .actors
                        .as_ref()
                        .and_then(|actors| actors.discovery.as_ref()),
                ),
                ending,
            )
            .map_err(|outcome| super::at(cut, outcome))?;
        pairs.expected.extend(expected);
        pairs.actual.extend(actual);
        self.compare_weapons(intro_frame, observed, &mut pairs)?;
        Ok(pairs)
    }

    fn compare_weapons(
        &self,
        IntroFrame { intro, .. }: IntroFrame<'_>,
        observed: ObservedCut<'_>,
        pairs: &mut screens::Pairs,
    ) -> Result<(), Outcome> {
        let ObservedCut {
            record,
            cut,
            ending,
            ..
        } = observed;
        if let Some(battle) = &intro.actors.battle {
            let room = intro
                .actors
                .rooms
                .as_ref()
                .ok_or_else(|| data_failure(Some(cut), "played battle room"))?;
            let (expected, actual) = self.missile_observations.played(
                record,
                crate::replay::intro_missiles::WeaponState {
                    shots: &room.actor.shots,
                    stock: intro.actors.ammunition(types::supplies::Ammo::Missiles),
                    selection: room.actor.carry.selection,
                    protection: intro.actors.cannon_protection(),
                },
                match ending {
                    CutEnd::Finished => Some(&battle.weapon_draws),
                    CutEnd::Unfinished => None,
                },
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

fn compare_intro_flashback_palette(
    record: &FrameRecord,
    colours: &render::Palette,
    pairs: &mut screens::Pairs,
) -> Result<(), Outcome> {
    if let Some((expected, actual)) = super::intro::flashback_composite_row(record, colours)? {
        pairs.expected.push(expected);
        pairs.actual.push(actual);
    }
    Ok(())
}

const fn intro_draw_boundary(cut: u64) -> bool {
    matches!(
        cut,
        569 | 2219
            | 2320
            | 2325
            | 2350
            | 2739
            | 3517
            | 3646
            | 4323
            | 4941
            | 5070
            | 5344
            | 6012
            | 6141
            | 6415
    )
}

const fn intro_picture_boundary(cut: u64) -> Option<bool> {
    match cut {
        2320 | 2325 => Some(false),
        2321 | 2326 => Some(true),
        _ => None,
    }
}

fn differs(expected: &[Observation], actual: &[Observation], cut: u64) -> Result<(), Outcome> {
    compare(expected, actual).map_err(|fault| match fault {
        CompareFault::Difference(field) => Outcome::Difference { cut, field },
        CompareFault::EmptyExpected
        | CompareFault::DuplicateField(_)
        | CompareFault::MissingActual(_) => data_failure(Some(cut), "played comparison schema"),
    })
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Compared {
    screen: Screen,
    counters: [Option<Counter>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Blank,
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Counter {
    FinishedFrames,
    Hold,
}

#[derive(Clone, Copy)]
struct UploadTiming {
    ending: CutEnd,
    elapsed: Option<u64>,
}

impl UploadTiming {
    fn at(ending: CutEnd, ended: Option<u64>, cut: u64) -> Self {
        Self {
            ending,
            elapsed: ended.map(|ended| cut.saturating_sub(ended)),
        }
    }
}

impl Compared {
    fn at(before: PowerOnState, after: PowerOnState, timing: UploadTiming) -> Self {
        let quiet =
            before.stage == PowerOnStage::BeforeLogo && after.stage == PowerOnStage::BeforeLogo;
        let finished_frames = match after.stage {
            PowerOnStage::Settling => {
                matches!(timing.elapsed, Some(elapsed) if elapsed >= CLEARING)
            }
            PowerOnStage::SoundLoading => true,
            PowerOnStage::BeforeLogo
            | PowerOnStage::Brightening
            | PowerOnStage::Held(_)
            | PowerOnStage::Dimming => matches!(timing.ending, CutEnd::Finished),
        };
        let finished_frames = if finished_frames {
            Some(Counter::FinishedFrames)
        } else {
            None
        };
        let hold = match (before.stage, after.stage) {
            (PowerOnStage::Held(_), PowerOnStage::Held(_)) => Some(Counter::Hold),
            _ => None,
        };
        Self {
            screen: if quiet { Screen::Blank } else { Screen::Whole },
            counters: [finished_frames, hold],
        }
    }

    fn observations(self, fields: &Fields) -> Vec<Observation> {
        let mut observed = Vec::from([match self.screen {
            Screen::Blank => {
                Observation::quantity("power-on.blank", i64::from(fields.screen & BLANK))
            }
            Screen::Whole => Observation::quantity(
                "power-on.screen",
                i64::from(fields.screen & (BLANK | LEVEL)),
            ),
        }]);
        observed.extend(self.counters.into_iter().flatten().filter_map(|counter| {
            match counter {
                Counter::FinishedFrames => Some(Observation::quantity(
                    "power-on.finished-frames",
                    i64::from(fields.finished_frames),
                )),
                Counter::Hold => fields
                    .hold
                    .map(|hold| Observation::quantity("power-on.hold", i64::from(hold))),
            }
        }));
        observed
    }
}

pub(crate) fn display(light: ScreenLight) -> u8 {
    let mut registers = Registers::default();
    game::exact::light::write(&mut registers, light);
    (if registers.is_forced_blank() {
        BLANK
    } else {
        0
    }) | registers.brightness.0
}

struct Fields {
    screen: u8,
    finished_frames: u16,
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
