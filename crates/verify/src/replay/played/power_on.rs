use super::intro::{Part, Scenes};
use super::platform::{Controller, polled};
use super::screens::{self, Asked, Borrowed, Queues};
use super::{Report, Stop, rows::Rows, word};
use crate::replay::compare::{CompareFault, Observation, compare};
use crate::replay::{data_failure, result::Outcome, unencodable};
use crate::source;
use crate::source::{NUM_DEMO_SETS, SAMUS_PROFILE};
use ::save_files::{BatteryImage, RunSnapshot};
use front_end::{Cartridge, CartridgeFrame, Content, FrameInput, Rules};
use game::exact::save_files::{Format, profile_bytes};
use game::production::played::front_end;
use game::production::played::power_on as runner;
use game::state::video::{DMA_CHANNELS, DmaChannel, Registers, Video};
use oracle_record::{ApuAccess, ApuAccessKind, FrameRecord};
use render::light::ScreenLight;
use scenes::boot::{DriverUpload, PowerOnStage, PowerOnState};
use std::path::Path;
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

pub(super) const BORROWED: &[&str] = &[
    "lag: whether each cut's frame of work finished, a vblank without NMI as not finished",
    "the boot's driver upload ended in the frame (CPU and audio timing until T1), from the interval's APU port writes: looked for at every cut, and an end outside the sound's load is bad data",
    "lag from the title on: how many frames of work finished in the interval, from the cut kind and the indexed extra requested NMI inside an interval; the total interrupt count must cover the work",
    "the random number as the game settles (shared-random's seeding of the boot), read from the record as the title begins",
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

pub(super) const MASKED: &[&str] = &[
    "room tiles, sprite pixels, non-weapon sprite attributes and layer mirrors (E1, E2, E3 and E4)",
    "partly written palette, text and sprite shadow buffers inside an interrupted stage or drawing pass (T1)",
    "the unproduced retained tail of room memory and the opening palette transfers (T1)",
    "flight sprites, station lettering, layer mirrors and preparation transfers outside the current rendering checks",
    "the random number at lag cuts during flight (T1)",
    "departure cinematics: in-progress setup transfers, flash scanline composition and retained HDMA channels 2 and 3",
];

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
    let mut booting = true;
    let mut began = previous.clone();
    for cut in 1..=end {
        let current = rows.record(cut)?;
        if current.video_frame != previous.video_frame.wrapping_add(1) {
            return Err(data_failure(Some(cut), "played rows join"));
        }
        let (owner, handed_on) = match run.step(&began, &previous, &current, cut) {
            Ok(output) => output,
            Err(outcome) => return Ok(report(held, Stop::At(outcome))),
        };
        let expected = screens::expected_mode(&current.wram, booting)
            .map_err(|outcome| super::at(cut, outcome))?;
        booting = expected == front_end::ModeKind::PowerOn;
        if expected != owner {
            return Ok(report(
                held,
                Stop::At(Outcome::Difference {
                    cut,
                    field: "game-mode.active".into(),
                }),
            ));
        }
        held = held.saturating_add(1);
        if cut < end
            && let Some(left) = handed_on
        {
            let continuation = run.flight(&left, &current, cut)?;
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

#[derive(Clone)]
struct Run {
    played: runner::Run,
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
}

#[derive(Clone)]
pub(super) struct SelectedFile {
    pub(super) format: Format,
    selected: Option<Slot>,
    started: RunSnapshot,
}

impl SelectedFile {
    fn new(cartridge: &Cartridge, format: Format) -> Result<Self, Outcome> {
        let started = cartridge
            .started()
            .cloned()
            .ok_or_else(|| data_failure(None, "Ceres flight requires the selected file"))?;
        Ok(Self {
            format,
            selected: cartridge.state.active,
            started,
        })
    }

    pub(super) fn observe(
        &self,
        cartridge: &mut Cartridge,
        record: &FrameRecord,
        cut: u64,
        entered: bool,
    ) -> Result<(), Outcome> {
        if entered {
            cartridge.state = super::flight::restored(
                &cartridge.state,
                cut,
                "Ceres arrival cartridge checkpoint",
            )?;
        }
        self.compare(cartridge, record, cut)
    }

    fn compare(
        &self,
        cartridge: &Cartridge,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<(), Outcome> {
        if cartridge.state.active != self.selected || cartridge.started() != Some(&self.started) {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.selected-file".into(),
            });
        }
        compare_battery(cartridge, &self.format, record, cut)
    }

    pub(super) const fn live(self, cartridge: Cartridge) -> LiveCartridge {
        LiveCartridge {
            cartridge,
            file: self,
        }
    }
}

#[derive(Clone)]
pub(super) struct LiveCartridge {
    pub(super) cartridge: Cartridge,
    pub(super) file: SelectedFile,
}

impl LiveCartridge {
    pub(super) fn observe(
        &mut self,
        record: &FrameRecord,
        cut: u64,
        frame: save_files::FrameOfWork,
    ) -> Result<(), Outcome> {
        self.cartridge
            .frame_end(&self.file.format, frame, super::finished(record))
            .map_err(|fault| Outcome::Unsupported {
                cut: Some(cut),
                dependency: format!("played cartridge {}", crate::replay::failure_text(&fault)),
            })?;
        self.file.compare(&self.cartridge, record, cut)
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

fn screens_fault(cut: u64, fault: runner::Fault) -> Outcome {
    let dependency = match fault {
        runner::Fault::Boot(fault) => {
            format!("cartridge startup {}", crate::replay::failure_text(&fault))
        }
        runner::Fault::Screens(fault) => {
            format!("played frame {}", crate::replay::failure_text(&fault))
        }
        runner::Fault::Flight(_)
        | runner::Fault::Sprites(_)
        | runner::Fault::Cartridge(_)
        | runner::Fault::OtherStage => {
            format!("played frame {}", crate::replay::failure_text(&fault))
        }
    };
    Outcome::Unsupported {
        cut: Some(cut),
        dependency,
    }
}

fn compare_working_profile(
    cartridge: &Cartridge,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let Some(run) = cartridge.started() else {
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

fn compare_carried_hardware(
    state: &front_end::State,
    cartridge: &Cartridge,
    format: &Format,
    record: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    compare_oam_dma(state.oam_dma(), record, cut)?;
    if matches!(state, front_end::State::Screens(_)) {
        compare_battery(cartridge, format, record, cut)?;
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
        let battery = BatteryImage::new(power_on.sram.to_vec())
            .ok_or_else(|| data_failure(Some(0), "power-on platform battery"))?;
        let path = rom;
        let rom = crate::replay::cartridge::open(path)?;
        let assets = crate::replay::cartridge::from_rom(&rom)?;
        let scenes = Scenes::from_rom(&rom, Part::Opening)?;
        let format = Format(assets.save.clone());
        let cartridge = Cartridge::power_on(&format, &battery);
        let video = Box::new(Video {
            dma: [DmaChannel::AT_POWER_ON; DMA_CHANNELS],
            ..Video::default()
        });
        Ok(Self {
            played: runner::Run::at_power_on(cartridge, video),
            extra_finished: rows.witnesses()?.front_end()?.extra_finished(row).to_vec(),
            format,
            content: Content {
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
                    pad: assets.scenes.demo,
                }),
            },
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
        previous: &FrameRecord,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<(front_end::ModeKind, Option<Box<front_end::State>>), Outcome> {
        let (before, cartridge) = self.screens(cut)?;
        let before = before.clone();
        let was_started = cartridge.started().is_some();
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
        let answers =
            Borrowed::read(began, previous, record).map_err(|outcome| super::at(cut, outcome))?;
        let stepped = self
            .played
            .step_screens(
                &self.format,
                &CartridgeFrame {
                    end: frame,
                    in_flight: pressed,
                    rules: &RULES,
                    content: &self.content,
                    platform: &answers,
                },
            )
            .map_err(|fault| screens_fault(cut, fault))?;
        if let Some(booted) = &stepped.booted
            && NUM_DEMO_SETS.read(&record.wram).ok() != Some(booted.demos.sets())
        {
            return Err(Outcome::Difference {
                cut,
                field: "save-files.demos".to_owned(),
            });
        }
        let after = self.compare_hand_on(stepped.left.as_deref(), was_started, record, cut)?;
        if ended {
            self.ended = Some(cut);
        }
        match (&before, after) {
            (front_end::State::PowerOn(before), front_end::State::PowerOn(after)) => {
                self.compare_power_on(before.model, after.model, record, finished, cut)
            }
            (_, front_end::State::Screens(after)) => {
                if self.queues.is_none() {
                    self.queues =
                        Some(Queues::read(previous).map_err(|outcome| super::at(cut, outcome))?);
                }
                self.sounds.extend(
                    stepped
                        .frame
                        .sounds
                        .into_iter()
                        .filter_map(screens::sound_code),
                );
                self.compare_screens(&after, previous, record, finished, cut)
            }
            (front_end::State::Screens(_), front_end::State::PowerOn(_)) => {
                Err(data_failure(Some(cut), "played front end back at power-on"))
            }
        }?;
        Ok((stepped.frame.mode, stepped.left))
    }

    fn compare_hand_on(
        &self,
        left: Option<&front_end::State>,
        was_started: bool,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<front_end::State, Outcome> {
        let (after, cartridge) = match (left, &self.played.stage) {
            (None, runner::Stage::Screens { state, cartridge }) => (state, cartridge),
            (
                Some(left),
                runner::Stage::Flight(runner::Flight {
                    cartridge: Some(cartridge),
                    ..
                }),
            ) => (left, cartridge),
            _ => return Err(data_failure(Some(cut), "played front end hand-on")),
        };
        compare_carried_hardware(after, cartridge, &self.format, record, cut)?;
        if !was_started {
            compare_working_profile(cartridge, record, cut)?;
        }
        Ok(after.clone())
    }

    fn screens(&self, cut: u64) -> Result<(&front_end::State, &Cartridge), Outcome> {
        match &self.played.stage {
            runner::Stage::Screens { state, cartridge } => Ok((state, cartridge)),
            runner::Stage::Flight(_) => Err(data_failure(Some(cut), "played front end in flight")),
        }
    }

    fn compare_carried_hardware(&self, record: &FrameRecord, cut: u64) -> Result<(), Outcome> {
        let (state, cartridge) = self.screens(cut)?;
        compare_carried_hardware(state, cartridge, &self.format, record, cut)
    }

    fn flight(
        &self,
        left: &front_end::State,
        record: &FrameRecord,
        cut: u64,
    ) -> Result<super::flight::Continuation, Outcome> {
        let runner::Stage::Flight(runner::Flight {
            cartridge: Some(cartridge),
            ..
        }) = &self.played.stage
        else {
            return Err(data_failure(Some(cut), "flight hand-on before the flight"));
        };
        let front_end::State::Screens(screens) = left else {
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
            screens: super::start::screens_before(&record.wram)?,
            play_time: cartridge
                .started()
                .ok_or_else(|| data_failure(None, "selected play time"))?
                .profile
                .play_time,
            language: intro.actors.entry.settings.language,
            health: room.actor.health,
            bindings: crate::replay::hud::Bindings::new(select, cancel),
            appearance: crate::replay::connected::AppearanceInputs {
                waiting: crate::replay::appearance::sounds_waiting(&record.wram)?,
                charge: player::appearance::Charge::new(0)
                    .ok_or_else(|| data_failure(None, "intro actor charge"))?,
                suit,
                grapple,
            },
            enemy_staging: Some(screens.enemy_staging),
            camera_frame: crate::replay::connected::camera_frame(&record.wram, &record.wram)?,
            quake: effects::quake::State {
                phase: effects::quake::QuakePhase(0),
                shake: None,
            },
        };
        super::intro::Departure {
            intro: intro.scene.clone(),
            frame: screens.counts.before_room(),
            controller: self.controller,
            carry,
        }
        .continue_flight(self.played.clone(), cut)
    }

    fn continue_flight(
        self,
        continuation: super::flight::Continuation,
        rows: &mut Rows<'_>,
        rom: &Path,
        previous: FrameRecord,
        cuts: core::ops::RangeInclusive<u64>,
    ) -> Result<(u64, Stop), Outcome> {
        let runner::Stage::Flight(runner::Flight {
            cartridge: Some(cartridge),
            ..
        }) = &continuation.run.stage
        else {
            return Err(data_failure(None, "Ceres flight requires the cartridge"));
        };
        let file = SelectedFile::new(cartridge, self.format)?;
        continuation.through(rows, rom, previous, cuts, Some(file))
    }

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

    fn compare_screens(
        &mut self,
        after: &front_end::Screens,
        previous: &FrameRecord,
        record: &FrameRecord,
        finished: bool,
        cut: u64,
    ) -> Result<(), Outcome> {
        self.controller = self.controller.read(record.pad.0, polled(record));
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
        use scenes::intro::state::FightVisibility;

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
                    room.encounter().order != scenes::discovery::state::DiscoveryOrder::Hidden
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
                (
                    intro.actors.ammunition(types::supplies::Ammo::Missiles),
                    room.actor.carry.selection,
                    battle.cannon_protection(),
                ),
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
        if let (true, Some(hold)) = (self.hold, fields.hold) {
            observed.push(Observation::quantity("power-on.hold", i64::from(hold)));
        }
        observed
    }
}

pub(super) fn display(light: ScreenLight) -> u8 {
    let mut registers = Registers::default();
    game::exact::light::write(&mut registers, light);
    (if registers.forced_blank { BLANK } else { 0 }) | registers.brightness.0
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
