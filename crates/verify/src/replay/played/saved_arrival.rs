use super::{Run, appearance, movement, ordinary, tests, witnesses};
use crate::replay::played::intro::{Part, Scenes};
use game::production::played::{self, arrival::Readiness, front_end, passage};
use game::production::saved_arrival::FirstCut;
use game::production::{
    Production, ProductionContent, ProductionRules, SceneContent, SceneFrame, SceneOutputs,
    Selection, System,
};
use game::state::video::Video;
use game::{ModeState, State, VideoState};
use scenes::boot::{DriverUpload, PowerOnStage, PowerOnState};
use scenes::file_select::{FileSelectStage, MenuPhase};
use scenes::options::{OptionsItem, OptionsStage};
use std::sync::Arc;
use types::{ControllerButton, Set};

struct Platform;

impl front_end::Platform for Platform {
    fn intro_timing(&self) -> front_end::IntroTiming {
        front_end::IntroTiming::Unspecified
    }
    fn sounds_waiting(&self) -> player::appearance::SoundsWaiting {
        player::appearance::SoundsWaiting::new(0).unwrap()
    }
    fn hurt(&self) -> Option<player::appearance::PulseObservations> {
        None
    }
    fn settled_random(&self) -> shared_random::RandomSequence {
        shared_random::RandomSequence {
            number: shared_random::RandomNumber(0x102),
        }
    }
    fn music(&self) -> Option<sound::MusicReply> {
        None
    }
}

fn front(production: &Production) -> &front_end::State {
    let Some(ModeState::FrontEnd(front)) = &production.state().mode else {
        panic!("front-end scope");
    };
    &front.state
}

fn room(production: &Production) -> &played::State {
    let Some(ModeState::Played(room)) = &production.state().mode else {
        panic!("played scope");
    };
    room
}

fn cartridge(production: &Production) -> &front_end::Cartridge {
    production.state().cartridge.as_deref().unwrap()
}

fn buttons(button: Option<ControllerButton>) -> Set<ControllerButton> {
    let mut pressed = Set::default();
    if let Some(button) = button {
        pressed[button] = true;
    }
    pressed
}

fn opening(production: &mut Production, switch_language: bool) {
    let mut switched = false;
    for cut in 1..=5_000 {
        let mut upload = DriverUpload::Continuing;
        let pressed = buttons(match front(production) {
            front_end::State::PowerOn(boot) => {
                if boot.model.stage == PowerOnStage::SoundLoading {
                    upload = DriverUpload::Ended;
                }
                None
            }
            front_end::State::Screens(screens) => match &screens.screen {
                front_end::Screen::Title(title)
                    if matches!(
                        title.stage,
                        scenes::title::TitleStage::Loading
                            | scenes::title::TitleStage::TitleScreen { .. }
                    ) =>
                {
                    Some(ControllerButton::Start)
                }
                front_end::Screen::FileSelect(file) if matches!(file.menu.stage, FileSelectStage::Menu(menu) if menu.phase == MenuPhase::Choosing) => {
                    Some(ControllerButton::A)
                }
                front_end::Screen::Options(options) => match options.menu.stage {
                    OptionsStage::Choosing(OptionsItem::StartGame)
                        if switch_language && !switched =>
                    {
                        Some(ControllerButton::Down)
                    }
                    OptionsStage::Choosing(
                        OptionsItem::EnglishText | OptionsItem::JapaneseText,
                    ) => {
                        switched = true;
                        Some(ControllerButton::A)
                    }
                    OptionsStage::Choosing(OptionsItem::StartGame) => Some(ControllerButton::A),
                    _ => None,
                },
                _ => None,
            },
        });
        let out = production
            .advance(
                SceneFrame::FrontEnd(front_end::Cut {
                    end: front_end::FrameInput {
                        work: scenes::menu::FrameEnd::OneFinished(pressed),
                        upload,
                    },
                    in_flight: pressed,
                    platform: &Platform,
                })
                .into(),
            )
            .unwrap_or_else(|fault| panic!("opening cut {cut}: {fault:?}"));
        if let Some(SceneOutputs::FrontEnd(report)) = out.scene
            && report.mode == front_end::Mode::Arrival
        {
            assert!(
                matches!(
                    report.cartridge_work,
                    Some((
                        ::save_files::FrameOfWork::Options(_),
                        ::save_files::SaveWork::SettingsFollowed
                    ))
                ),
                "saved report cartridge work at {cut}"
            );
            tests::diagnostic(format_args!(
                "SAVED ARRIVAL opening report constructed cut {cut}"
            ));
            return;
        }
    }
    panic!("opening never releases saved Arrival");
}

fn passing(start: Readiness, finished: bool) -> passage::Passing {
    passage::Passing {
        timing: passage::Timing {
            work_begun: true.into(),
            work_done: finished.into(),
            publishes: finished.into(),
            shaft_slide_latch: false.into(),
        },
        admitted: passage::Admitted {
            contents: rooms::doors::ContentsProgress::BeforeSet,
            enemy_tiles: passage::EnemyTileTransfer::Waiting,
            shaft_background: played::room_tiles::ShaftBackground::Pending,
            shaft_raster: passage::ShaftRaster::Pending,
            room_hdma: passage::RoomHdma::Hold,
            audio: passage::PassageAudio {
                shaft_reply: None,
                sounds_sent: false.into(),
                music: sound::MusicReply {
                    waiting: sound::MusicWaiting::Ready,
                    set: None,
                    track: sound::MusicHeard::Silence,
                },
            },
            random: None,
            start,
        },
    }
}

#[test]
#[ignore = "native saved-slot battery and player ROM; constructed controls and room readiness"]
fn saved_ceres_reaches_rooms_through_ordinary_production() {
    let sources = tests::sources();
    let lock = super::read_lock(&sources).unwrap();
    let mut rows = super::open_rows(&sources, &lock, "any-ceres-arrival").unwrap();
    let native = rows.record(1).unwrap();
    let imported = ordinary::Content {
        movement: movement::Content::load(&sources.rom).unwrap(),
        appearance: appearance::Content::load(&sources.rom).unwrap(),
    };
    let witnesses = witnesses::indexed().unwrap();
    let borrowed = Run::from_record(&native, &imported, &witnesses).unwrap();
    let rom = crate::replay::cartridge::open(&sources.rom).unwrap();
    let opening_scenes = Scenes::from_rom(&rom, Part::Opening).unwrap();
    let content = Arc::new((*borrowed.played).clone());
    let rules = Arc::new(borrowed.played.rules().clone());
    let battery = ::save_files::BatteryImage::new(native.sram.to_vec()).unwrap();
    let (slot, original) = exercise(
        &native,
        &borrowed,
        (&content, &rules),
        &opening_scenes.content,
        &battery,
        true,
    );
    let mut invented = original;
    invented.profile.energy.count = 73;
    invented.profile.energy.capacity = 199;
    invented.profile.ammunition[types::supplies::Ammo::Missiles] = types::supplies::Stock {
        count: 4,
        capacity: 5,
    };
    invented.profile.controls[types::save_files::Control::Shoot] =
        types::save_files::Binding::Button(ControllerButton::Y);
    invented.profile.play_time.minutes = types::PlayMinutes::new(12).unwrap();
    invented.profile.owned.items[types::Item::MorphBall] = true;
    invented.profile.in_use.items[types::Item::MorphBall] = true;
    invented.progress.stations.0.insert(2);
    invented.progress.maps_collected[types::Area::Crateria] = true;
    let mut writer = front_end::Cartridge::power_on(&content.cartridge_format, &battery);
    writer.state.active = Some(slot);
    writer.state.run = Some(invented.clone());
    writer
        .frame_end(
            &content.cartridge_format,
            ::save_files::FrameOfWork::Flight(::save_files::FlightFrame::HandsOn),
            scenes::cut::CutEnd::Finished,
        )
        .unwrap();
    let saved = writer.image(&content.cartridge_format);
    let (_, loaded) = exercise(
        &native,
        &borrowed,
        (&content, &rules),
        &opening_scenes.content,
        &saved,
        false,
    );
    assert_eq!(loaded.profile.energy, invented.profile.energy);
    assert_eq!(loaded.profile.controls, invented.profile.controls);
    assert_eq!(loaded.progress.stations, invented.progress.stations);
}

fn exercise(
    native: &oracle_record::FrameRecord,
    borrowed: &Run<'_>,
    (content, rules): (&Arc<played::Content>, &Arc<played::Rules>),
    opening_scenes: &scenes::intro::IntroContent,
    battery: &::save_files::BatteryImage,
    switch_language: bool,
) -> (types::file_select::Slot, ::save_files::RunSnapshot) {
    let mut video = Video::default();
    video.memory.vram[0x7fff] = 0xbeef;
    let world = State {
        mode: Some(ModeState::FrontEnd(Box::new(front_end::Continuation {
            state: front_end::State::PowerOn(front_end::Boot {
                model: PowerOnState::AT_POWER_ON,
            }),
        }))),
        video: Some(VideoState::Platform(Box::new(video))),
        cartridge: Some(Box::new(front_end::Cartridge::power_on(
            &content.cartridge_format,
            battery,
        ))),
        ..State::default()
    };
    let mut production = Production::admit(
        (
            Box::new(world),
            Selection::from_fn(|system| system == System::Scene),
        ),
        ProductionContent {
            scene: Some(SceneContent::FrontEnd(Arc::new(
                front_end::CheckpointContent {
                    scenes: front_end::Content {
                        intro: opening_scenes.clone(),
                        actors: None,
                    },
                    format: content.cartridge_format.clone(),
                },
            ))),
            ..ProductionContent::default()
        },
        ProductionRules {
            front_end: Some(front_end::Rules::REFERENCE),
            ..ProductionRules::default()
        },
    )
    .unwrap();
    opening(&mut production, switch_language);

    let (pending, inherited_video) = match (front(&production), &production.state().video) {
        (front_end::State::Screens(screens), Some(VideoState::Platform(video))) => {
            match &screens.screen {
                front_end::Screen::SavedArrival(pending) => (pending.clone(), video.clone()),
                _ => panic!("saved Arrival report produced no pending entry"),
            }
        }
        _ => panic!("pending Arrival worked on the report cut"),
    };
    let slot = cartridge(&production).state.active.unwrap();
    let original = ::save_files::SaveFiles::new(
        content.cartridge_format.clone(),
        front_end::Cartridge::power_on(&content.cartridge_format, battery).state,
    )
    .read_slot(slot)
    .unwrap();
    let ::save_files::ReadOutcome::Decoded(original) = original.outcome else {
        panic!("the independently read slot must be usable");
    };
    assert!(
        pending.start.run == original,
        "saved payload at the Options report"
    );
    let battery = cartridge(&production).image(&content.cartridge_format);
    assert_eq!(
        cartridge(&production).state.pending,
        ::save_files::PendingAction::Idle
    );
    assert_eq!(
        pending.start.settings.language != original.profile.settings.language,
        switch_language,
        "saved final Options setting"
    );
    let mut expected = (*original).clone();
    expected.profile.settings = pending.start.settings;
    assert!(
        cartridge(&production).started() == Some(&expected),
        "saved effective settings"
    );
    if !switch_language {
        let mut duplicate = cartridge(&production).clone();
        duplicate
            .frame_end(
                &content.cartridge_format,
                ::save_files::FrameOfWork::Flight(::save_files::FlightFrame::HandsOn),
                scenes::cut::CutEnd::Finished,
            )
            .unwrap();
        assert!(
            duplicate.image(&content.cartridge_format) == battery,
            "the duplicate fixture has the same battery image"
        );
        tests::diagnostic(format_args!(
            "SAVED ARRIVAL duplicate control has identical battery image"
        ));
    }
    let mut restored = production
        .restore_from(&production.save().unwrap())
        .unwrap();
    assert!(restored == production, "saved pending checkpoint");
    assert_eq!(
        production.state().video.as_ref().unwrap().image(),
        inherited_video.as_ref()
    );
    let before_clock = production.state().frame_clock.unwrap();

    let input = &borrowed.room.inputs;
    let hud = super::hud::frame(
        &borrowed.room.hud,
        super::seed_controller(native).unwrap(),
        None,
    );
    let first = passing(Readiness::StandardBackground { accepted: 1 }, false);
    let cut = SceneFrame::SavedArrival(FirstCut {
        content,
        rules,
        frame: played::Frame {
            inputs: input,
            passing: &first,
            hud: &hud,
        },
    });
    let mut wrong = Arc::unwrap_or_clone(Arc::clone(content));
    std::mem::swap(
        &mut wrong.cartridge_format.0.completed,
        &mut wrong.cartridge_format.0.incomplete,
    );
    let wrong = Arc::new(wrong);
    let SceneFrame::SavedArrival(first_cut) = cut else {
        unreachable!()
    };
    let bad_cut = SceneFrame::SavedArrival(FirstCut {
        content: &wrong,
        ..first_cut
    });
    assert!(
        production.advance(bad_cut.into()).is_err(),
        "saved cartridge format must match"
    );
    assert!(restored == production, "saved format refusal keeps pending");

    let out = production.advance(cut.into()).unwrap();
    assert!(
        restored.advance(cut.into()).unwrap() == out,
        "saved restored first output"
    );
    assert!(restored == production, "saved restored first owner state");
    let Some(SceneOutputs::SavedArrival(start)) = out.scene else {
        panic!("saved first station request");
    };
    assert_eq!(
        start.station.load,
        rooms::RoomLoadRequest::Named(rooms::NamedStart::StationStart)
    );
    assert_eq!(start.station.station, types::StationId(0));
    assert_eq!(start.room.room.cartridge_work, None);
    assert_eq!(
        room(&production).health.energy.whole.get(),
        expected.profile.energy.count,
        "saved energy"
    );
    assert_eq!(
        room(&production).play_time,
        expected.profile.play_time,
        "saved play time"
    );
    assert_eq!(
        production
            .state()
            .progress
            .as_ref()
            .unwrap()
            .inventory
            .supplies
            .energy_capacity
            .get(),
        expected.profile.energy.capacity,
        "saved capacity"
    );
    assert_eq!(
        production.state().frame_clock.unwrap().finished_frames,
        before_clock.finished_frames
    );
    assert_eq!(cartridge(&production).state.active, Some(slot));
    assert!(
        cartridge(&production).started() == Some(&expected),
        "saved retained selected run"
    );
    let video = production.state().video.as_ref().unwrap().image();
    assert_eq!(video.memory.vram[0x7fff], 0xbeef, "saved inherited VRAM");
    assert!(
        &video.memory.vram[0x4000..0x4800]
            == &content.graphics.as_ref().unwrap().standard.background[..0x800],
        "saved first standard graphics"
    );
    assert_eq!(
        room(&production).arrival.arrival.brightness,
        render::light::ScreenLight::BLACK
    );
    assert_eq!(
        game::exact::encode::light::read(&video.committed),
        Some(render::light::ScreenLight::BLACK),
        "saved first physical light"
    );
    let progress = production.state().progress.as_ref().unwrap();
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
    if !switch_language {
        assert!(
            progress.stations[types::Area::Crateria].contains(&types::StationId(2)),
            "saved visited station"
        );
        assert!(progress.maps[types::Area::Crateria].is_known(), "saved map");
    }
    assert!(
        production.advance(cut.into()).is_err(),
        "saved entry consumed once"
    );
    restored = production
        .restore_from(&production.save().unwrap())
        .unwrap();
    assert!(restored == production, "saved first room checkpoint");

    let before_hud = room(&production).hud.explored;
    let mut hud_seen = false;
    let mut handoff = false;
    let readiness = [
        Readiness::StandardObjectsFinished,
        Readiness::BeamGraphics,
        Readiness::RoomEffects,
        Readiness::EnemyGraphics,
        Readiness::EnemyActors,
        Readiness::FinalMusicWait,
    ];
    for (cut, start) in readiness
        .into_iter()
        .chain(std::iter::repeat(Readiness::NotYet))
        .take(180)
        .enumerate()
    {
        let readiness = if hud_seen && room(&production).arrival.preparing() {
            Readiness::Ready
        } else {
            start
        };
        let passing = passing(readiness, true);
        let work = SceneFrame::Played(
            played::Frame {
                inputs: input,
                passing: &passing,
                hud: &hud,
            }
            .into(),
        );
        let prior_play_time = room(&production).play_time;
        let direct = production
            .advance(work.into())
            .unwrap_or_else(|fault| panic!("saved room cut {cut}: {fault:?}"));
        assert!(
            restored.advance(work.into()).unwrap() == direct,
            "saved continuation output at {cut}"
        );
        assert!(restored == production, "saved continuation state at {cut}");
        let Some(SceneOutputs::Played(out)) = direct.scene else {
            panic!("saved ordinary room output at {cut}");
        };
        assert!(
            out.blackout.is_none(),
            "saved arrival produced blackout work at {cut}"
        );
        let out = out.room;
        assert_eq!(
            out.cartridge_work,
            Some((
                ::save_files::FrameOfWork::Arrival,
                ::save_files::SaveWork::Nothing
            )),
            "saved cartridge request and receipt at room cut {cut}"
        );
        assert_eq!(
            cartridge(&production).state.pending,
            ::save_files::PendingAction::Idle,
            "saved pending cartridge work at {cut}"
        );
        assert!(
            cartridge(&production).image(&content.cartridge_format) == battery,
            "saved battery at {cut}"
        );
        if out.opening_hud.is_some() {
            hud_seen = true;
            assert_eq!(
                room(&production).hud.explored,
                before_hud,
                "saved Ceres map"
            );
            assert_eq!(
                room(&production).hud.shown.energy,
                expected.profile.energy.count,
                "saved HUD energy"
            );
            tests::diagnostic(format_args!("SAVED ARRIVAL hud room cut {cut}"));
        }
        if handoff {
            assert!(out.next_mode.is_none(), "saved Rooms handoff occurs once");
            assert_ne!(
                room(&production).play_time,
                prior_play_time,
                "saved next ordinary room work"
            );
            break;
        }
        if out.next_mode == Some(front_end::Mode::Rooms) {
            let video = production.state().video.as_ref().unwrap().image();
            assert_eq!(
                game::exact::encode::light::read(&video.committed),
                Some(render::light::ScreenLight::FULL),
                "saved final physical light at room cut {cut}"
            );
            handoff = true;
            tests::diagnostic(format_args!("SAVED ARRIVAL Rooms handoff room cut {cut}"));
        }
    }
    assert!(hud_seen, "saved profile reached the HUD");
    assert!(handoff, "saved Arrival reached ordinary Rooms");
    (slot, *original)
}
