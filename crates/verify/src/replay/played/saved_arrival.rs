#![cfg(test)]
use flow::modes::OpeningMusicState;

use super::{Run, ordinary, tests, witnesses};
use crate::replay::{data_failure, result::Outcome};
use game::production::played::{self, arrival::Readiness, front_end, passage};
use game::production::saved_arrival::FirstCut;
use game::production::{
    Content, Production, Rules, SceneContent, SceneFrame, SceneOutputs, System,
};
use game::state::video::Video;
use game::{ModeState, State, VideoState};
use scenes::boot::{DriverUpload, SOUND_LOADING};
use scenes::file_select::{FileSelectStage, FileSelectState, MenuPhase, MenuState};
use scenes::options::{OptionsItem, OptionsStage};
use scenes::title::{TitleStage, TitleState};
use types::{ControllerButton, Set};

fn front(production: &Production) -> &front_end::State<OpeningMusicState> {
    production.front_end().expect("front-end scope")
}

fn room(production: &Production) -> &played::State {
    production.played().expect("played scope")
}

fn cartridge(production: &Production) -> &front_end::Cartridge {
    production.cartridge().unwrap()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LanguageChoice {
    Change,
    Keep,
}

enum OpeningChoice {
    DuringUpload(DriverUpload),
    Press(ControllerButton),
    SelectLanguage,
    VerifySplitDispatch,
    Wait,
}

fn opening_button(screen: &front_end::Screen, language: LanguageChoice) -> OpeningChoice {
    use front_end::Screen;
    match screen {
        Screen::Title(TitleState {
            stage: TitleStage::Loading | TitleStage::TitleScreen { .. },
            ..
        }) => OpeningChoice::Press(ControllerButton::Start),
        Screen::FileSelect(front_end::FileSelect {
            menu:
                FileSelectState {
                    stage:
                        FileSelectStage::Menu(MenuState {
                            phase: MenuPhase::Choosing,
                            ..
                        }),
                    ..
                },
            ..
        }) => OpeningChoice::Press(ControllerButton::A),
        Screen::Options(options) => options_button(options.menu.stage, language),
        Screen::Title(_) | Screen::FileSelect(_) | Screen::Intro(_) | Screen::SavedArrival(_) => {
            OpeningChoice::Wait
        }
    }
}

const fn options_button(stage: OptionsStage, language: LanguageChoice) -> OpeningChoice {
    match stage {
        OptionsStage::Choosing(OptionsItem::StartGame) => match language {
            LanguageChoice::Change => OpeningChoice::Press(ControllerButton::Down),
            LanguageChoice::Keep => OpeningChoice::Press(ControllerButton::A),
        },
        OptionsStage::Choosing(OptionsItem::EnglishText | OptionsItem::JapaneseText) => {
            OpeningChoice::SelectLanguage
        }
        OptionsStage::HandedOn(_) => OpeningChoice::VerifySplitDispatch,
        OptionsStage::Loading(_)
        | OptionsStage::Brightening(_)
        | OptionsStage::Choosing(OptionsItem::ControllerSettings | OptionsItem::SpecialSettings)
        | OptionsStage::Special(_)
        | OptionsStage::DissolvingOut(_)
        | OptionsStage::DissolvingIn(_)
        | OptionsStage::Leaving { .. }
        | OptionsStage::Returning(_) => OpeningChoice::Wait,
    }
}

fn opening_choice(
    front: &front_end::State<OpeningMusicState>,
    language: LanguageChoice,
) -> OpeningChoice {
    match front {
        front_end::State::PowerOn(boot) => {
            OpeningChoice::DuringUpload(if boot.position == SOUND_LOADING {
                DriverUpload::Ended
            } else {
                DriverUpload::Continuing
            })
        }
        front_end::State::Screens(screens) => opening_button(&screens.screen, language),
    }
}

fn opening(
    production: &mut Production,
    language: LanguageChoice,
    room: FirstCut<'_>,
) -> Result<(), Outcome> {
    let Released { report, cut } = released_opening(production, language, room)?;
    check_saved_report(&report, cut);
    Ok(())
}

struct Released {
    report: Box<front_end::FrameReport>,
    cut: u64,
}

fn released_opening(
    production: &mut Production,
    mut language: LanguageChoice,
    room: FirstCut<'_>,
) -> Result<Released, Outcome> {
    for cut in 1..=5_000 {
        let menu_cut =
            |button| SceneFrame::FrontEnd(front_cut(menu_end(button), DriverUpload::Continuing));
        let frame = match opening_choice(front(production), language) {
            OpeningChoice::DuringUpload(upload) => SceneFrame::FrontEnd(front_cut(
                scenes::menu::FrameEnd::OneFinished(Set::default()),
                upload,
            )),
            OpeningChoice::Press(button) => menu_cut(Some(button)),
            OpeningChoice::SelectLanguage => {
                language = LanguageChoice::Keep;
                menu_cut(Some(ControllerButton::A))
            }
            OpeningChoice::VerifySplitDispatch => {
                let end = front_cut(
                    scenes::menu::FrameEnd::OneFinished(Set::from_iter(None)),
                    DriverUpload::Continuing,
                );
                split_dispatch(production, room, end);
                SceneFrame::FrontEnd(end)
            }
            OpeningChoice::Wait => menu_cut(None),
        };
        let outcome = production
            .advance(frame.into())
            .map_err(|_| data_failure(Some(cut), "opening cut refused"))?;
        if let Some(report) = released_arrival(outcome.scene) {
            return Ok(Released { report, cut });
        }
    }
    Err(data_failure(None, "opening never releases saved Arrival"))
}

fn released_arrival(scene: Option<SceneOutputs>) -> Option<Box<front_end::FrameReport>> {
    let Some(SceneOutputs::FrontEnd(report)) = scene else {
        return None;
    };
    if report.music.active == front_end::Mode::Arrival {
        Some(report)
    } else {
        None
    }
}

fn menu_end(button: Option<ControllerButton>) -> scenes::menu::FrameEnd {
    scenes::menu::FrameEnd::OneFinished(Set::from_iter(button))
}

fn check_saved_report(report: &front_end::FrameReport, cut: u64) {
    let work = report.cartridge_work.as_ref();
    assert_ne!(
        work.and_then(options_settings),
        None,
        "saved report cartridge work at {cut}"
    );
    assert_eq!(
        work.map(|done| &done.receipt),
        Some(&::save_files::SaveWork::SettingsFollowed),
        "saved report cartridge work at {cut}"
    );
    tests::diagnostic(&format!(
        "SAVED ARRIVAL opening report constructed cut {cut}"
    ));
}

const fn options_settings(work: &front_end::CartridgeWork) -> Option<&types::options::Settings> {
    match &work.frame {
        ::save_files::FrameOfWork::Options(settings) => Some(settings),
        ::save_files::FrameOfWork::FileSelect(_)
        | ::save_files::FrameOfWork::Flight(_)
        | ::save_files::FrameOfWork::Arrival => None,
    }
}

fn front_cut(work: scenes::menu::FrameEnd, upload: DriverUpload) -> front_end::Cut {
    front_end::Cut {
        end: front_end::FrameInput {
            load: flow::modes::MusicLoadTiming::MayReturn,
            work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
            work,
            upload,
        },
        in_flight: match work {
            scenes::menu::FrameEnd::OneFinished(pressed) => pressed,
            scenes::menu::FrameEnd::NoneFinished | scenes::menu::FrameEnd::TwoFinished(_) => {
                Set::default()
            }
        },
        intro: flow::modes::IntroCutTiming::Ordinary,
    }
}

fn split_dispatch(production: &Production, first: FirstCut<'_>, end: front_end::Cut) {
    let mut whole = production.clone();
    let direct = whole
        .advance_front_end(end)
        .expect("missing whole dispatch");
    let held = held_dispatch(production);
    let saved = held.save().unwrap();
    let mut split = held.restore_from(&saved).unwrap();
    assert_eq!(
        split.advance(SceneFrame::SavedArrival(first).into()).err(),
        Some(game::production::ProductionFault::WrongScope)
    );
    assert!(
        split.save().unwrap() == saved,
        "restoration must preserve the saved checkpoint"
    );
    let retired = split.advance_front_end(end).expect("missing retirement");
    assert_eq!(retired.cartridge_work, direct.cartridge_work);
    retired_dispatch(&whole, split, end);
}

fn held_dispatch(production: &Production) -> Production {
    let mut split = production.clone();
    let held = split
        .advance_front_end(front_cut(
            scenes::menu::FrameEnd::NoneFinished,
            DriverUpload::Continuing,
        ))
        .expect("missing early dispatch");
    assert_eq!(held.cartridge_work, None);
    assert_eq!(held.music.active, front_end::Mode::Arrival);
    split
}

fn retired_dispatch(whole: &Production, mut split: Production, end: front_end::Cut) {
    assert!(whole == &split, "split dispatch must commit the same world");
    assert_eq!(
        split.advance(SceneFrame::FrontEnd(end).into()).err(),
        Some(game::production::ProductionFault::Unsupported(
            game::production::Unsupported::FrontEnd(front_end::Fault::ModeEnd)
        ))
    );
    assert!(
        *whole == split,
        "the outgoing screen cannot run after dispatch"
    );
}

fn passing(start: Readiness, work_done: rooms::doors::PassageWork) -> passage::Passing {
    use rooms::doors::{PassagePublication, PassageSounds, PassageWork};
    passage::Passing {
        timing: passage::Timing {
            work_begun: session::modes::WorkStart::Began,
            work_done,
            publishes: match work_done {
                PassageWork::Ready => PassagePublication::Publishes,
                PassageWork::Pending => PassagePublication::Held,
            },
            shaft_slide_latch: PassagePublication::Held,
        },
        admitted: passage::Admitted {
            blocks: tilemap::Run::Runs,
            contents: rooms::doors::ContentsProgress::BeforeSet,
            enemy_tiles: passage::EnemyTileTransfer::Waiting,
            shaft_background: played::ShaftBackground::Pending,
            audio: passage::PassageAudio {
                service: passage::RoomSoundService::All(sound::EffectService::Withheld),
                sounds_sent: PassageSounds::Pending,
                music: sound::MusicReply {
                    waiting: sound::MusicWaiting::Ready,
                    set: None,
                    track: sound::MusicHeard::Silence,
                },
            },
            start,
        },
    }
}

#[test]
#[ignore = "native saved-slot battery and player ROM; constructed controls and room readiness"]
fn saved_ceres_reaches_rooms_through_ordinary_production() -> Result<(), Outcome> {
    let sources = tests::sources();
    let lock = super::read_lock(&sources).unwrap();
    let mut rows = super::open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let native = rows.record(1).unwrap();
    let first_upload = rows.record(2).unwrap();
    let standard_bg3 = first_upload.vram.get(0x4000..0x4800).expect("BG3 tiles");
    let imported = ordinary::Content::load(&sources.rom).unwrap();
    let witnesses = witnesses::indexed().unwrap();
    let borrowed = Run::from_record(&native, &imported, &witnesses).unwrap();
    let battery = game::exact::save_files::BatteryImage::new(native.sram.clone()).unwrap();
    let arrival = ArrivalFixture {
        room_seed: borrowed.room,
        native,
        played: borrowed.played.content().clone(),
        rules: borrowed.played.rules().clone(),
        opening_scenes: imported.assets.scenes.intro.scene.clone(),
        flight: game::production::flight_admission::CheckpointContent::from_cartridge(
            &imported.assets,
            crate::replay::music_request::bank()?,
        ),
    };
    let SelectedRun {
        slot,
        snapshot: original,
    } = arrival.exercise(standard_bg3, &battery, LanguageChoice::Change)?;
    let invented = invented_control(original);
    let saved = saved_control(
        &arrival.played.cartridge_format,
        &battery,
        slot,
        invented.clone(),
    );
    let SelectedRun {
        snapshot: loaded, ..
    } = arrival.exercise(standard_bg3, &saved, LanguageChoice::Keep)?;
    check_reloaded_control(&loaded, &invented);
    Ok(())
}

fn check_reloaded_control(
    loaded: &::save_files::RunSnapshot,
    invented: &::save_files::RunSnapshot,
) {
    assert_eq!(
        loaded.profile.energy, invented.profile.energy,
        "reloaded energy matches the saved control"
    );
    assert_eq!(loaded.profile.controls, invented.profile.controls);
    assert!(
        loaded.progress.stations == invented.progress.stations,
        "reloaded stations match the saved control"
    );
}

fn saved_control(
    format: &game::exact::save_files::Format,
    battery: &game::exact::save_files::BatteryImage,
    slot: types::file_select::Slot,
    invented: ::save_files::RunSnapshot,
) -> game::exact::save_files::BatteryImage {
    let mut writer = front_end::Cartridge::power_on(format, battery);
    writer.state.activate(slot);
    writer.state.hold_run(invented);
    writer
        .frame_end(
            format,
            ::save_files::FrameOfWork::Flight(::save_files::FlightFrame::HandsOn),
            scenes::cut::CutEnd::Finished,
        )
        .unwrap();
    writer.image(format).unwrap()
}

fn invented_control(original: ::save_files::RunSnapshot) -> ::save_files::RunSnapshot {
    let profile = original.profile;
    let energy = types::supplies::Stock {
        count: 73,
        capacity: 199,
    };
    let mut ammunition = profile.ammunition;
    ammunition[types::supplies::Ammo::Missiles] = types::supplies::Stock {
        count: 4,
        capacity: 5,
    };
    let mut controls = profile.controls;
    controls[types::save_files::Control::Shoot] =
        types::save_files::Binding::Button(ControllerButton::Y);
    let original_time = profile.play_time;
    let play_time = types::PlayTime {
        minutes: types::PlayMinutes::new(12).unwrap(),
        ..original_time
    };
    let mut owned = profile.owned;
    owned.items.insert(types::Item::MorphBall);
    let mut in_use = profile.in_use;
    in_use.items.insert(types::Item::MorphBall);
    let progress = invented_progress(original.progress);
    ::save_files::RunSnapshot {
        profile: ::save_files::PlayerProfile {
            energy,
            ammunition,
            controls,
            play_time,
            owned,
            in_use,
            ..profile
        },
        progress,
        ..original
    }
}

fn invented_progress(progress: ::save_files::Progress) -> ::save_files::Progress {
    let ::save_files::ContentFlags(mut stations) = progress.stations;
    let _ = stations.insert(2);
    let mut maps_collected = progress.maps_collected;
    maps_collected.insert(types::Area::Crateria);
    ::save_files::Progress {
        stations: ::save_files::ContentFlags(stations),
        maps_collected,
        ..progress
    }
}

struct ArrivalFixture {
    flight: game::production::flight_admission::CheckpointContent,
    room_seed: Option<super::seed::Room>,
    native: oracle_record::FrameRecord,
    played: played::Content,
    rules: played::Rules,
    opening_scenes: scenes::intro::IntroContent,
}

impl ArrivalFixture {
    fn check_station_identity(&self, saved_arrival: &Production) -> Result<(), Outcome> {
        let sources = tests::sources();
        let lock = super::read_lock(&sources)?;
        let seed = super::open_rows(&sources, &lock, "any-fly-to-ceres")?.record(0)?;
        let mut start = super::flight::seeded(&seed)?;
        start
            .owners
            .journey
            .arrive_in(render::light::ScreenLight::FULL);
        let mut flight =
            Production::seed_flight(start.owners, start.frame, self.flight.clone()).unwrap();
        let rooms =
            game::production::RoomAdmission::new(self.played.clone(), self.rules.clone()).unwrap();
        rooms.after_flight(&mut flight).unwrap();
        tests::check_active_rules(
            saved_arrival,
            Rules {
                played: Some(self.rules.clone()),
                ..Rules::default()
            },
        );
        let saved = saved_arrival.save().unwrap();
        let restored = flight
            .restore_from(&saved)
            .expect("flight and saved arrival share Station identity");
        assert!(restored.eq(saved_arrival), "Flight restores the saved room");
        let snapshot = rooms
            .restore(&saved)
            .expect("direct admission shares Station identity");
        assert!(
            rooms.admit(snapshot).unwrap().eq(saved_arrival),
            "direct admission restores the saved room"
        );
        Ok(())
    }

    fn exercise(
        &self,
        standard_bg3: &[u16],
        battery: &game::exact::save_files::BatteryImage,
        language: LanguageChoice,
    ) -> Result<SelectedRun, Outcome> {
        let mut production = boot(&self.played, &self.opening_scenes, battery);
        let room = self.room_seed.as_ref().unwrap();
        let controller = super::seed_controller(&self.native)?;
        let input = super::samus::with_physical_controls(
            &room.inputs.at_seed(&self.native.wram)?,
            &self.native.wram,
            controller,
            None,
        )?;
        let hud = super::hud::frame(&room.hud, controller);
        let first = passing(
            Readiness::StandardBackground,
            rooms::doors::PassageWork::Pending,
        );
        let first_cut = FirstCut {
            content: &self.played,
            rules: &self.rules,
            frame: played::Frame {
                inputs: &input,
                passing: &first,
                hud,
            },
        };
        opening(&mut production, language, first_cut)?;
        let saved = selected(&production, &self.played, battery, language)?;
        let restored = first_room(&mut production, first_cut, &saved, standard_bg3)?;
        self.check_station_identity(&production)?;
        continue_in_rooms(&mut production, restored, first_cut, &saved)?;
        Ok(saved.run)
    }
}

struct SelectedRun {
    slot: types::file_select::Slot,
    snapshot: ::save_files::RunSnapshot,
}

struct Selected {
    run: SelectedRun,
    expected: ::save_files::RunSnapshot,
    battery: game::exact::save_files::BatteryImage,
    inherited_video: Box<Video>,
    language: LanguageChoice,
}

fn boot(
    content: &played::Content,
    opening_scenes: &scenes::intro::IntroContent,
    battery: &game::exact::save_files::BatteryImage,
) -> Production {
    let mut video = Video::default();
    tests::write_words(&mut video.memory.vram, 0x7fff, &[0xbeef]);
    Production::admit_world(
        State {
            mode: Some(ModeState::FrontEnd(Box::new(front_end::Continuation {
                state: front_end::State::AT_POWER_ON,
            }))),
            video: Some(VideoState::Platform(Box::new(video))),
            cartridge: Some(Box::new(front_end::Cartridge::power_on(
                &content.cartridge_format,
                battery,
            ))),
            ..State::default()
        },
        types::set_of([System::Scene]),
        Content {
            scene: Some(SceneContent::FrontEnd(Box::new(
                front_end::CheckpointContent {
                    scenes: front_end::Content {
                        music: data::assets::music::bank().unwrap(),
                        intro: opening_scenes.clone(),
                        actors: None,
                    },
                    format: content.cartridge_format.clone(),
                },
            ))),
            ..Content::default()
        },
        Rules {
            ceres_flight: Some(game::production::flight_admission::Rules::REFERENCE),
            ..tests::one_hit_opening()
        },
    )
    .unwrap()
}

fn selected(
    production: &Production,
    content: &played::Content,
    battery: &game::exact::save_files::BatteryImage,
    language: LanguageChoice,
) -> Result<Selected, Outcome> {
    let ReportedArrival {
        start,
        video: inherited_video,
    } = reported_arrival(production)?;
    let slot = cartridge(production).state.active.unwrap();
    let decoded = decoded_slot(content, battery, slot)?;
    assert!(start.run == decoded, "saved payload at the Options report");
    let battery_image = cartridge(production)
        .image(&content.cartridge_format)
        .unwrap();
    check_options_report(production, &start, &decoded, language);
    let original = *decoded;
    let expected = with_settings(&original, start.settings);
    assert!(
        cartridge(production).started() == Some(&expected),
        "saved effective settings"
    );
    if language == LanguageChoice::Keep {
        assert_duplicate_battery(production, content, &battery_image);
    }
    Ok(Selected {
        run: SelectedRun {
            slot,
            snapshot: original,
        },
        expected,
        battery: battery_image,
        inherited_video,
        language,
    })
}

struct ReportedArrival {
    start: ::save_files::SavedStart,
    video: Box<Video>,
}

fn reported_arrival(production: &Production) -> Result<ReportedArrival, Outcome> {
    let front_end::State::Screens(screens) = front(production) else {
        return Err(data_failure(
            None,
            "pending Arrival worked on the report cut",
        ));
    };
    let Some(VideoState::Platform(video)) = production.video_state() else {
        return Err(data_failure(
            None,
            "pending Arrival worked on the report cut",
        ));
    };
    let front_end::Screen::SavedArrival(pending) = &screens.screen else {
        return Err(data_failure(
            None,
            "saved Arrival report produced no pending entry",
        ));
    };
    Ok(ReportedArrival {
        start: pending.start.clone(),
        video: video.clone(),
    })
}

fn check_options_report(
    production: &Production,
    start: &::save_files::SavedStart,
    decoded: &::save_files::RunSnapshot,
    language: LanguageChoice,
) {
    assert_eq!(
        cartridge(production).state.pending,
        ::save_files::PendingAction::Idle
    );
    assert_eq!(
        start.settings.language != decoded.profile.settings.language,
        language == LanguageChoice::Change,
        "saved final Options setting"
    );
}

fn decoded_slot(
    content: &played::Content,
    battery: &game::exact::save_files::BatteryImage,
    slot: types::file_select::Slot,
) -> Result<Box<::save_files::RunSnapshot>, Outcome> {
    let reading = ::save_files::SaveFiles::new(
        content.cartridge_format.rules(),
        front_end::Cartridge::power_on(&content.cartridge_format, battery).state,
    )
    .read_slot(slot)
    .unwrap();
    let ::save_files::ReadOutcome::Decoded(decoded) = reading.outcome else {
        return Err(data_failure(
            None,
            "the independently read slot must be usable",
        ));
    };
    Ok(decoded)
}

fn with_settings(
    original: &::save_files::RunSnapshot,
    settings: types::options::Settings,
) -> ::save_files::RunSnapshot {
    let copied = original.clone();
    let profile = copied.profile;
    ::save_files::RunSnapshot {
        profile: ::save_files::PlayerProfile {
            settings,
            ..profile
        },
        ..copied
    }
}

fn assert_duplicate_battery(
    production: &Production,
    content: &played::Content,
    battery_image: &game::exact::save_files::BatteryImage,
) {
    let mut duplicate = cartridge(production).clone();
    duplicate
        .frame_end(
            &content.cartridge_format,
            ::save_files::FrameOfWork::Flight(::save_files::FlightFrame::HandsOn),
            scenes::cut::CutEnd::Finished,
        )
        .unwrap();
    assert!(
        &duplicate.image(&content.cartridge_format).unwrap() == battery_image,
        "the duplicate fixture has the same battery image"
    );
    tests::diagnostic("SAVED ARRIVAL duplicate control has identical battery image");
}

fn first_room(
    production: &mut Production,
    first_cut: FirstCut<'_>,
    saved: &Selected,
    standard_bg3: &[u16],
) -> Result<Production, Outcome> {
    let mut restored = checkpoint(production, "saved pending checkpoint");
    assert!(
        production.video().unwrap() == saved.inherited_video.as_ref(),
        "saved pending video equals the inherited image"
    );
    let before_clock = production.frame_clock().unwrap();

    let cut = SceneFrame::SavedArrival(first_cut);
    refuse_wrong_format(production, &restored, first_cut);

    let out = production.advance(cut.into()).unwrap();
    assert!(
        restored.advance(cut.into()).unwrap() == out,
        "saved restored first output"
    );
    assert!(&restored == production, "saved restored first owner state");
    let Some(SceneOutputs::SavedArrival(start)) = out.scene else {
        return Err(data_failure(None, "saved first station request"));
    };
    check_first_station(&start);
    check_first_room(
        production,
        saved,
        before_clock.finished_frames,
        standard_bg3,
    );
    assert_eq!(
        production.advance(cut.into()).err(),
        Some(game::production::ProductionFault::WrongScope),
        "saved entry consumed once"
    );
    Ok(checkpoint(production, "saved first room checkpoint"))
}

fn check_first_station(start: &game::production::saved_arrival::Started) {
    assert_eq!(start.station.destination, types::NamedStart::StationStart);
    assert_eq!(start.station.station, types::StationId(0));
    assert_eq!(start.room.room.cartridge_work, None);
}

fn checkpoint(production: &Production, message: &str) -> Production {
    let restored = production
        .restore_from(&production.save().unwrap())
        .unwrap();
    assert!(&restored == production, "{message}");
    restored
}

fn refuse_wrong_format(
    production: &mut Production,
    restored: &Production,
    first_cut: FirstCut<'_>,
) {
    let mut wrong = first_cut.content.clone();
    let game::exact::save_files::Format(layout) = &mut wrong.cartridge_format;
    std::mem::swap(&mut layout.completed, &mut layout.incomplete);
    let bad_cut = SceneFrame::SavedArrival(FirstCut {
        content: &wrong,
        ..first_cut
    });
    assert_eq!(
        production.advance(bad_cut.into()).err(),
        Some(game::production::ProductionFault::WrongScope),
        "saved cartridge format must match"
    );
    assert!(restored == production, "saved format refusal keeps pending");
}

fn check_first_room(
    production: &Production,
    saved: &Selected,
    before_finished: u16,
    standard_bg3: &[u16],
) {
    let expected = &saved.expected;
    assert_eq!(
        room(production).health.energy.whole.get(),
        expected.profile.energy.count,
        "saved energy"
    );
    assert_eq!(
        room(production).play_time,
        expected.profile.play_time,
        "saved play time"
    );
    let progress = production.progress().unwrap();
    assert_eq!(
        progress.inventory.supplies.energy_capacity.get(),
        expected.profile.energy.capacity,
        "saved capacity"
    );
    assert_eq!(
        production.frame_clock().unwrap().finished_frames,
        before_finished
    );
    assert_eq!(cartridge(production).state.active, Some(saved.run.slot));
    assert!(
        cartridge(production).started() == Some(expected),
        "saved retained selected run"
    );
    assert_initial_video(production, standard_bg3);
    assert_loaded_progress(production, saved);
}

fn assert_initial_video(production: &Production, standard_bg3: &[u16]) {
    let room_video = super::room(production).unwrap().video;
    assert_eq!(
        room_video.published_light,
        Some(render::light::ScreenLight::BLACK),
        "saved first published light"
    );
    let video = &room_video.video;
    assert!(
        video.memory.vram.as_slice().get(0x7fff) == Some(&0xbeef),
        "saved inherited VRAM"
    );
    assert!(
        video.memory.vram.as_slice().get(0x4000..0x4800) == Some(standard_bg3),
        "saved first standard graphics"
    );
    assert_eq!(
        room(production).arrival.arrival.brightness,
        render::light::ScreenLight::BLACK
    );
    assert_eq!(
        game::exact::encode::light::read(&video.committed),
        Some(render::light::ScreenLight::BLACK),
        "saved first physical light"
    );
}

fn assert_loaded_progress(production: &Production, saved: &Selected) {
    let expected = &saved.expected;
    let progress = production.progress().unwrap();
    assert_eq!(
        progress.inventory.supplies.ammunition, expected.profile.ammunition,
        "saved ammo"
    );
    assert_eq!(
        progress.inventory.items_switched_on, expected.profile.in_use.items,
        "saved active equipment"
    );
    assert_eq!(
        progress.inventory.beams_switched_on, expected.profile.in_use.beams,
        "saved active beams"
    );
    assert_eq!(
        progress.events, expected.progress.events,
        "saved progress events"
    );
    if saved.language == LanguageChoice::Keep {
        assert_eq!(
            progress.stations[types::Area::Crateria].get(&types::StationId(2)),
            Some(&types::StationId(2)),
            "saved visited station"
        );
        assert_ne!(
            progress.maps[types::Area::Crateria],
            session::progress::MapStatus::Unmapped,
            "saved map"
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArrivalHud {
    Waiting,
    Published,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoomsHandoff {
    Waiting,
    Sent,
}

fn assert_idle_cartridge(
    production: &Production,
    content: &played::Content,
    saved: &Selected,
    cut: usize,
) {
    assert_eq!(
        cartridge(production).state.pending,
        ::save_files::PendingAction::Idle,
        "saved pending cartridge work at {cut}"
    );
    assert!(
        cartridge(production)
            .image(&content.cartridge_format)
            .unwrap()
            == saved.battery,
        "saved battery at {cut}"
    );
}

fn continue_in_rooms(
    production: &mut Production,
    restored: Production,
    first_cut: FirstCut<'_>,
    saved: &Selected,
) -> Result<(), Outcome> {
    match rooms_until_handoff(production, restored, first_cut, saved)? {
        RoomsEnd::Handed {
            hud_seen,
            output,
            prior_play_time,
        } => {
            check_single_handoff(production, &output, prior_play_time);
            assert_rooms_handoff(hud_seen, RoomsHandoff::Sent);
        }
        RoomsEnd::Exhausted { hud_seen, handoff } => assert_rooms_handoff(hud_seen, handoff),
    }
    Ok(())
}

enum RoomsEnd {
    Handed {
        hud_seen: ArrivalHud,
        output: Box<played::Outputs>,
        prior_play_time: types::PlayTime,
    },
    Exhausted {
        hud_seen: ArrivalHud,
        handoff: RoomsHandoff,
    },
}

fn rooms_until_handoff(
    production: &mut Production,
    mut restored: Production,
    first_cut: FirstCut<'_>,
    saved: &Selected,
) -> Result<RoomsEnd, Outcome> {
    let before_hud = room(production).hud.explored;
    let mut hud_seen = ArrivalHud::Waiting;
    let mut handoff = RoomsHandoff::Waiting;
    for cut in 0..180 {
        let passing = saved_passing(production, hud_seen, readiness_at(cut));
        let frame = played::Frame {
            passing: &passing,
            ..first_cut.frame
        };
        let work = SceneFrame::Played(frame.into());
        let prior_play_time = room(production).play_time;
        let out = advance_both(production, &mut restored, work, cut)?;
        let room_output = room_work(out, cut);
        assert_idle_cartridge(production, first_cut.content, saved, cut);
        if room_output.opening_hud.is_some() {
            hud_seen = ArrivalHud::Published;
            check_saved_hud(production, saved, &before_hud, cut);
        }
        if handoff == RoomsHandoff::Sent {
            return Ok(RoomsEnd::Handed {
                hud_seen,
                output: Box::new(room_output),
                prior_play_time,
            });
        }
        if room_output.next_mode == Some(front_end::Mode::Rooms) {
            check_full_light(production, cut);
            handoff = RoomsHandoff::Sent;
        }
    }
    Ok(RoomsEnd::Exhausted { hud_seen, handoff })
}

const SAVED_READINESS: [Readiness; 6] = [
    Readiness::StandardObjectsFinished,
    Readiness::BeamGraphics,
    Readiness::RoomEffects,
    Readiness::EnemyGraphics,
    Readiness::EnemyActors,
    Readiness::FinalMusicWait,
];

fn advance_both(
    production: &mut Production,
    restored: &mut Production,
    work: SceneFrame<'_>,
    cut: usize,
) -> Result<Box<game::production::RoomOutput>, Outcome> {
    let direct = production
        .advance(work.into())
        .map_err(|_| data_failure(u64::try_from(cut).ok(), "saved room cut refused"))?;
    assert!(
        restored.advance(work.into()).unwrap() == direct,
        "saved continuation output at {cut}"
    );
    assert!(restored == production, "saved continuation state at {cut}");
    let Some(SceneOutputs::Played(out)) = direct.scene else {
        return Err(data_failure(
            u64::try_from(cut).ok(),
            "saved ordinary room output",
        ));
    };
    Ok(out)
}

fn check_single_handoff(
    production: &Production,
    room_output: &played::Outputs,
    prior_play_time: types::PlayTime,
) {
    assert_eq!(
        room_output.next_mode, None,
        "saved Rooms handoff occurs once"
    );
    assert_ne!(
        room(production).play_time,
        prior_play_time,
        "saved next ordinary room work"
    );
}

fn readiness_at(cut: usize) -> Readiness {
    SAVED_READINESS
        .get(cut)
        .copied()
        .unwrap_or(Readiness::NotYet)
}

fn saved_passing(
    production: &Production,
    hud_seen: ArrivalHud,
    start: Readiness,
) -> passage::Passing {
    passing(
        arrival_readiness(production, hud_seen, start),
        rooms::doors::PassageWork::Ready,
    )
}

fn arrival_readiness(production: &Production, hud_seen: ArrivalHud, start: Readiness) -> Readiness {
    if hud_seen == ArrivalHud::Published && room(production).arrival.is_preparing() {
        Readiness::Ready
    } else {
        start
    }
}

fn room_work(out: Box<game::production::RoomOutput>, cut: usize) -> played::Outputs {
    assert_eq!(
        out.blackout, None,
        "saved arrival produced blackout work at {cut}"
    );
    let room_output = out.room;
    assert_eq!(
        room_output.cartridge_work.as_ref(),
        Some(&front_end::CartridgeWork {
            frame: ::save_files::FrameOfWork::Arrival,
            receipt: ::save_files::SaveWork::Nothing,
        }),
        "saved cartridge request and receipt at room cut {cut}"
    );
    room_output
}

fn check_saved_hud(
    production: &Production,
    saved: &Selected,
    before_hud: &::hud::MapCellSet,
    cut: usize,
) {
    assert!(
        &room(production).hud.explored == before_hud,
        "saved Ceres map"
    );
    assert_eq!(
        room(production).hud.shown.energy,
        saved.expected.profile.energy.count,
        "saved HUD energy"
    );
    tests::diagnostic(&format!("SAVED ARRIVAL hud room cut {cut}"));
}

fn check_full_light(production: &Production, cut: usize) {
    let video = production.video().unwrap();
    assert_eq!(
        game::exact::encode::light::read(&video.committed),
        Some(render::light::ScreenLight::FULL),
        "saved final physical light at room cut {cut}"
    );
    tests::diagnostic(&format!("SAVED ARRIVAL Rooms handoff room cut {cut}"));
}

fn assert_rooms_handoff(hud_seen: ArrivalHud, handoff: RoomsHandoff) {
    assert_eq!(
        hud_seen,
        ArrivalHud::Published,
        "saved profile reached the HUD"
    );
    assert_eq!(
        handoff,
        RoomsHandoff::Sent,
        "saved Arrival reached ordinary Rooms"
    );
}
