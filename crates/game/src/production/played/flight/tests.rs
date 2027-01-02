use super::{Fault, FlightWork, Journey, Stage, State};
use crate::production::flight_admission::Cut;
use flow::modes::{MusicLoadTiming, OpeningMusicState};
use render::SpriteSet;
use render::budget;
use render::colour_effects::{ColourEffect, ColourEffectRef, ColourEffectsState};
use render::light::ScreenLight;
use render::plane::{PlaneAngle, PlaneZoom};
use render::sprite::SpriteFigure;
use scenes::flight::state::{
    Keystroke, RushSpeed, Scene, SceneSetup, SceneTurn, SpriteColourRows, SpriteLooks, WholePlace,
};
use scenes::flight::{Flight, Rules};
use scenes::menu::FrameEnd;
use sound::{MusicAdmission, MusicChange, MusicPasses, MusicRequest, MusicSet, MusicTrack};
use types::Pair;
use types::program::{Frames, Program, Step};

const ENGINE: ColourEffectRef = ColourEffectRef(1);
const LIGHT: ColourEffectRef = ColourEffectRef(2);
const AT: WholePlace = Pair { x: 0, y: 0 };

fn scene() -> Scene {
    Scene {
        origin: AT,
        setup: SceneSetup {
            angle: PlaneAngle(0x20),
            zoom: PlaneZoom::new(48).unwrap(),
            plane: AT,
            stars: AT,
            speed: RushSpeed(0),
        },
        turn: SceneTurn {
            engine_accent: ENGINE,
            navigation_light: LIGHT,
            angle: PlaneAngle(0),
            plane: AT,
            sprites: enum_map::EnumMap::default(),
            vortex: None,
        },
        label: Program(Vec::from([
            Step::Show {
                shows: Keystroke::Pause,
                hold: Frames::ONE,
            },
            Step::End,
        ])),
        vortex: Program(Vec::from([Step::End])),
        looks: SpriteLooks {
            rushing_stars: SpriteFigure::EMPTY,
            drifting: enum_map::EnumMap::from_array(std::array::repeat(SpriteFigure::EMPTY)),
            vortex: enum_map::EnumMap::from_array(std::array::repeat(SpriteFigure::EMPTY)),
        },
        colours: SpriteColourRows {
            rushing_stars: SpriteSet::FIRST,
            drifting: enum_map::EnumMap::from_array(std::array::repeat(SpriteSet::FIRST)),
            vortex: SpriteSet::FIRST,
        },
    }
}

fn authored_flight() -> Flight {
    Flight {
        scene: scene(),
        rules: Rules::REFERENCE,
        sprite_budget: budget::Rules::REFERENCE,
    }
}

fn cut(end: FrameEnd) -> Cut {
    Cut {
        work: session::modes::WorkStart::Began,
        end,
        load: MusicLoadTiming::MayReturn,
    }
}

fn finished() -> Cut {
    cut(FrameEnd::OneFinished(types::Set::default()))
}

struct Rig {
    clock: crate::production::played::frame::State,
    opening: OpeningMusicState,
    scene: Flight,
    bank: sound::MusicBank,
}

impl Rig {
    fn new() -> Self {
        Self {
            clock: crate::production::played::tests::clock(),
            opening: OpeningMusicState::POWER_ON,
            scene: authored_flight(),
            bank: data::assets::music::bank().unwrap(),
        }
    }

    fn step(&mut self, journey: &mut Journey, end: Cut) -> Result<super::Report, Fault> {
        journey.step(
            FlightWork {
                clock: &mut self.clock,
                opening: &mut self.opening,
                scene: &self.scene,
                bank: &self.bank,
            },
            end,
        )
    }
}

fn setup_requests() -> [MusicRequest; 2] {
    [
        MusicRequest {
            change: MusicChange::Set(MusicSet::CERES),
            delay: MusicPasses::MINIMUM,
            admission: MusicAdmission::DropAtSeven,
        },
        MusicRequest {
            change: MusicChange::Track(MusicTrack::STATION_THEME),
            delay: MusicPasses::of::<14>(),
            admission: MusicAdmission::KeepAtSeven,
        },
    ]
}

#[test]
fn the_setup_reports_music_requests_in_order() {
    let mut rig = Rig::new();
    let mut journey = Journey::start();
    let lagged = rig.step(&mut journey, cut(FrameEnd::NoneFinished));
    assert_eq!(lagged.unwrap().scene, None);
    let report = rig.step(&mut journey, finished()).unwrap().scene.unwrap();
    assert_eq!(report.music, setup_requests());
    let lagged_again = rig.step(&mut journey, cut(FrameEnd::NoneFinished));
    assert_eq!(lagged_again.unwrap().scene, None);
    let finished_report = rig.step(&mut journey, finished()).unwrap().scene.unwrap();
    assert_eq!(finished_report.music, []);
}

#[test]
fn a_lagged_frame_opens_the_pass_without_advancing_the_flight() {
    let mut rig = Rig::new();
    let mut journey = Journey::start();
    let report = rig.step(&mut journey, cut(FrameEnd::NoneFinished));
    assert_eq!(report.unwrap().scene, None);
    assert_eq!(journey.stage, Stage::Flight(State::begins()));
    assert_eq!(rig.opening.pass(), flow::modes::OpeningMusicPass::Open);
}

#[test]
fn the_flight_plays_to_its_end_and_then_hands_on() {
    let mut rig = Rig::new();
    let mut journey = Journey::start();
    let brightness = (1..1000)
        .map(|_| rig.step(&mut journey, finished()).unwrap().scene.unwrap())
        .find(scenes::flight::FlightReport::has_arrived)
        .expect("the flight ends")
        .brightness;
    assert_eq!(brightness, ScreenLight::BLACK);
    assert_eq!(
        rig.step(&mut journey, cut(FrameEnd::NoneFinished))
            .unwrap()
            .scene,
        None
    );
    assert_eq!(
        journey.stage,
        Stage::Arrival(ScreenLight::BLACK),
        "the lagged handoff hands on the dark screen"
    );

    let waiting = journey;
    assert_eq!(rig.step(&mut journey, finished()), Err(Fault::RoomBegun));
    assert_eq!(journey, waiting);
}

fn waiting_owners() -> crate::production::flight_admission::Continuation<OpeningMusicState> {
    use crate::production::flight_admission;
    let initial = crate::production::played::tests::state(Vec::new());
    flight_admission::Continuation {
        journey: Journey::start(),
        effects: ColourEffectsState::all_free(flight_admission::Rules::REFERENCE.effects.places),
        opening: OpeningMusicState::POWER_ON,
        palette: render::Palette::BLACK,
        sprites: None,
        goal: flight_admission::RoomGoal::Fresh,
        arrival: flight_admission::ArrivalCarry {
            play_time: initial.play_time,
            language: types::options::Language::English,
            health: initial.health,
            quake: initial.quake,
            enemy_staging: Some(crate::production::played::room_video::EnemyStaging::Cleared),
        },
    }
}

fn picture(scene: Scene) -> data::assets::flight::CeresFlight {
    use data::assets::art::{Tile, TileSheet};
    use data::assets::explosion::SCENE_SHEET_TILES;
    let mut effects = render::colour_effects::EffectContent::new();
    for reference in [ENGINE, LIGHT] {
        let show =
            types::program::clip::show(Vec::from([render::Colour::new(31).unwrap()]), Frames::ONE);
        let index = u8::try_from(reference.0).unwrap();
        let effect = ColourEffect::new(index, Program(Vec::from([show, Step::End]))).unwrap();
        let _ = effects.insert(reference, effect);
    }
    let mut art = data::assets::flight::Art {
        letters: std::collections::BTreeMap::new(),
        sprite_tiles: TileSheet(std::iter::repeat_n(Tile::default(), SCENE_SHEET_TILES).collect()),
        palette: render::Palette::BLACK,
        effects,
    };
    let cell = data::assets::art::Cell::from_tilemap_word(0xad33);
    let _ = art.letters.insert('Q', cell);
    data::assets::flight::CeresFlight { scene, art }
}

fn gunship() -> crate::production::flight_admission::Gunship {
    use data::assets::art::{AffineTileIndex, Tile, TileSheet};
    use data::assets::explosion::{AFFINE_DRAWING_CELLS, STATION_PLANE_LAYOUT, StationMap};
    let drawing =
        |index| std::iter::repeat_n(AffineTileIndex(index), AFFINE_DRAWING_CELLS).collect();
    let tile = Tile(std::array::repeat(std::array::repeat(4)));
    let tiles = std::iter::repeat_n(tile, STATION_PLANE_LAYOUT.count());
    crate::production::flight_admission::Gunship {
        front: StationMap {
            drawing: drawing(1),
            outside: AffineTileIndex(3),
        },
        rear: drawing(2),
        tiles: TileSheet(tiles.collect()),
    }
}

fn checkpoint_content(
    art: Scene,
    rules: crate::production::flight_admission::Rules,
) -> crate::production::flight_admission::CheckpointContent {
    crate::production::flight_admission::CheckpointContent::new(
        crate::production::flight_admission::Assets {
            flight: picture(art),
            gunship: gunship(),
        },
        crate::exact::save_files::Format::test_format(),
        rules,
        data::assets::music::bank().unwrap(),
    )
}

fn admit(
    art: Scene,
    rules: crate::production::flight_admission::Rules,
) -> crate::production::Production {
    crate::production::Production::seed_flight(
        waiting_owners(),
        crate::production::played::tests::clock(),
        checkpoint_content(art, rules),
    )
    .unwrap()
}

fn restored_production(
    saved: &crate::production::SavedProduction,
    art: Scene,
    rules: crate::production::flight_admission::Rules,
) -> crate::production::Production {
    use crate::production::{Content, Rules, SceneContent};
    let content = Content {
        scene: Some(SceneContent::CeresFlight(Box::new(checkpoint_content(
            art, rules,
        )))),
        ..Content::default()
    };
    let production_rules = Rules {
        ceres_flight: Some(rules),
        ..Rules::default()
    };
    crate::production::Production::restore(saved, content, production_rules).unwrap()
}

#[test]
fn ceres_flight_keeps_its_sprite_layout_across_a_lagged_start_and_restore() {
    use crate::production::flight_admission;
    use crate::state::video::ObjectSelect;

    let rules = flight_admission::Rules::REFERENCE;
    let mut live = admit(scene(), rules);
    let held = live.advance_flight(cut(FrameEnd::NoneFinished)).unwrap();
    assert_eq!(held.scene, None);
    let mut restored = restored_production(&live.save().unwrap(), scene(), rules);
    let video = restored.video().unwrap();
    for view in [video.batch.registers, video.committed, video.published] {
        assert_eq!(view.objects, ObjectSelect(3));
        assert_eq!(view.forced_blank, crate::state::video::ForcedBlank::Active);
        assert_eq!(view.brightness, crate::state::video::Brightness(0));
    }
    let _ = restored.advance_flight(finished()).unwrap();
    assert_eq!(restored.video().unwrap().committed.objects, ObjectSelect(3));
}

#[test]
fn only_starting_flight_seeds_the_admitted_light() {
    use crate::production::{Production, flight_admission};
    use crate::state::video::{Brightness, ForcedBlank};
    use render::light::Level;
    use scenes::flight::state::FlightStage;
    for (stage, level, blank) in [
        (FlightStage::Starting, Brightness(15), ForcedBlank::Active),
        (
            FlightStage::WaitingForMusic,
            Brightness(0),
            ForcedBlank::Inactive,
        ),
    ] {
        let initial = waiting_owners();
        let journey = Journey {
            stage: Stage::Flight(State {
                stage,
                brightness: ScreenLight::Blank(Level::FULL),
                ..State::begins()
            }),
            ..initial.journey
        };
        let owners = flight_admission::Continuation { journey, ..initial };
        let run = Production::seed_flight(
            owners,
            crate::production::played::tests::clock(),
            checkpoint_content(scene(), flight_admission::Rules::REFERENCE),
        )
        .unwrap();
        let video = run.video().unwrap();
        for view in [video.batch.registers, video.committed, video.published] {
            assert_eq!(view.brightness, level);
            assert_eq!(view.forced_blank, blank);
        }
    }
}

fn check_gunship(live: &crate::production::Production, drawing: u16) {
    let video = live.video().unwrap();
    let words = video.memory.vram.as_slice();
    let (map, rest) = words
        .split_at_checked(data::assets::explosion::AFFINE_DRAWING_CELLS)
        .unwrap();
    assert_eq!(map.iter().find(|&&word| word != (0x0400 | drawing)), None);
    assert_eq!(rest.first(), Some(&0x0403));
}

#[test]
fn the_gunship_waits_for_setup_and_resumes_from_the_held_frame() {
    let rules = crate::production::flight_admission::Rules::REFERENCE;
    let mut live = admit(scene(), rules);
    let original = live.video().unwrap().clone();
    let _ = live.advance_flight(cut(FrameEnd::NoneFinished)).unwrap();
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    assert_eq!(restored.video(), Some(&original));
    let _ = restored.advance_flight(finished()).unwrap();
    check_gunship(&restored, 1);
}

fn refuses_changed_inputs(
    saved: &crate::production::SavedProduction,
    art: &Scene,
    rules: crate::production::flight_admission::Rules,
) {
    use crate::production::AdmissionFault;
    let base_art = art.clone();
    let origin = Pair {
        x: 1,
        y: base_art.origin.y,
    };
    let different_art = Scene { origin, ..base_art };
    assert_eq!(
        admit(different_art, rules).restore_from(saved),
        Err(AdmissionFault::ContentChanged)
    );
    let rhythm = render::light::FadeCount::constant::<2>();
    let different_rules = crate::production::flight_admission::Rules {
        scene: Rules { rhythm },
        ..rules
    };
    assert_eq!(
        admit(art.clone(), different_rules).restore_from(saved),
        Err(AdmissionFault::RulesChanged)
    );
}

#[test]
fn pending_arrival_restores_and_refuses_different_admitted_inputs() {
    use crate::production::{AdmissionFault, SceneFrame, System, flight_admission};
    let art = scene();
    let rules = flight_admission::Rules::REFERENCE;
    let arrival = waiting_owners().arrival;
    let mut live = admit(art.clone(), rules);
    let _ = (0..1000)
        .map(|_| live.advance_flight(finished()).unwrap().scene.unwrap())
        .find(scenes::flight::FlightReport::has_arrived);
    assert_ne!(live.flight().unwrap().journey.pending_arrival(), None);
    let saved = live.save().unwrap();
    assert_eq!(live.restore_from(&saved).unwrap(), live);

    refuses_changed_inputs(&saved, &art, rules);
    let mut unselected = saved.clone();
    unselected.selection.remove(System::Scene);
    assert_eq!(
        live.restore_from(&unselected),
        Err(AdmissionFault::WrongScope)
    );

    let mut restored = restored_production(&saved, art, rules);
    let input = SceneFrame::CeresFlight(cut(FrameEnd::NoneFinished));
    let report =
        ceres_flight(restored.advance(input.into()).unwrap().scene).expect("a Ceres flight report");
    assert_eq!(report.scene, None);
    assert_eq!(report.music.events.len(), 1);
    assert_ne!(
        report
            .music
            .events
            .iter()
            .position(|event| matches!(event, flow::modes::OpeningEvent::Admitted(_))),
        None
    );
    let state = restored.flight().expect("restored flight owner");
    assert_eq!(state.arrival, arrival);
    assert_eq!(state.journey.stage, Stage::Arrival(ScreenLight::BLACK));
}

fn ceres_flight(scene: Option<crate::production::SceneOutputs>) -> Option<Box<super::Report>> {
    let Some(crate::production::SceneOutputs::CeresFlight(report)) = scene else {
        return None;
    };
    Some(report)
}

#[test]
fn the_arrival_handoff_starts_the_selected_room_sprite_budget() {
    use crate::production::{RoomAdmission, flight_admission, played};
    let sprites = budget::Rules {
        slots: budget::TableSize::new(32).unwrap(),
    };
    let rooms = RoomAdmission::new(
        played::tests::sprite_budget::with_station_start(),
        played::Rules {
            sprites,
            ..played::tests::rules()
        },
    )
    .unwrap();
    let mut journey = admit(scene(), flight_admission::Rules::REFERENCE);
    let _ = (0..1000)
        .map(|_| journey.advance_flight(finished()).unwrap().scene.unwrap())
        .find(scenes::flight::FlightReport::has_arrived);
    assert_eq!(
        journey.video().unwrap().batch.sprites.rules(),
        budget::Rules::REFERENCE
    );
    let _ = journey.advance_flight(cut(FrameEnd::NoneFinished)).unwrap();
    rooms.after_flight(&mut journey).unwrap();
    assert_eq!(
        journey.video().unwrap().batch.sprites,
        budget::Cursor::start(sprites)
    );
    let saved = journey.save().unwrap();
    let mut restored = journey.restore_from(&saved).unwrap();
    assert_eq!(restored, journey);
    for live in [&mut journey, &mut restored] {
        played::tests::sprite_budget::publish_arrival(live);
        let video = live.video().unwrap();
        assert_eq!(video.batch.sprites.rules(), sprites);
        assert_eq!(video.memory.oam, video.batch.oam);
        assert_eq!(video.memory.oam.low.get(32).unwrap().x, 1);
        assert_eq!(video.memory.oam.high.get(8), Some(&0x55));
    }
    assert_eq!(restored, journey);
}

#[test]
fn incompatible_flight_output_keeps_the_original_scene_and_unpublished_video() {
    use crate::production::{flight_admission, sprite_budget::Refusal};
    let rules = flight_admission::Rules {
        sprites: budget::Rules {
            slots: budget::TableSize::new(256).unwrap(),
        },
        ..flight_admission::Rules::REFERENCE
    };
    let mut journey = admit(scene(), rules);
    let before = journey.save().unwrap();
    let limit = crate::exact::sprites::Unencodable::OutsideTheTable;
    assert_eq!(
        journey.advance_flight(finished()).err(),
        Some(flight_admission::AdvanceFault::Sprites(
            Refusal::Unencodable(limit)
        ))
    );
    assert_eq!(journey.save().unwrap(), before);
    assert_eq!(
        journey.video().unwrap().batch.sprites.rules(),
        rules.sprites
    );
}

fn at_the_turn(scene: Scene) -> crate::production::Production {
    use crate::production::flight_admission;
    use effects::palette::Request::Start;
    use scenes::flight::FlightPictureRequest::ColourEffect;

    let turn = scene.turn;
    let rules = flight_admission::Rules::REFERENCE;
    let mut live = admit(scene, rules);
    let _ = (0..1000)
        .map(|_| live.advance_flight(finished()).unwrap().scene.unwrap())
        .find(|report| {
            report
                .picture_requests
                .contains(&ColourEffect(Start(turn.engine_accent)))
        })
        .expect("the turn starts the engine accent");
    live
}

#[test]
fn the_turn_lights_hold_their_order_and_resume_together() {
    use crate::production::flight_admission;
    use render::colour_effects::Place;
    let scene = scene();
    let turn = scene.turn;
    let rules = flight_admission::Rules::REFERENCE;
    let mut live = at_the_turn(scene);
    check_gunship(&live, 2);
    let state = &live.flight().unwrap().effects;
    let running = state.places.iter().filter_map(|place| match place {
        Place::Running(light) => Some(light.effect),
        Place::Free => None,
    });
    assert_eq!(
        running.collect::<Vec<_>>(),
        [turn.engine_accent, turn.navigation_light]
    );
    let mut restored = live.restore_from(&live.save().unwrap()).unwrap();
    let held = restored
        .advance_flight(cut(FrameEnd::NoneFinished))
        .unwrap();
    assert_eq!(held.scene, None);
    assert_eq!(&restored.flight().unwrap().effects, state);
    assert_eq!(restored.video(), live.video());
    let mut resumed = live.restore_from(&restored.save().unwrap()).unwrap();
    let _ = resumed.advance_flight(finished()).unwrap();
    check_gunship(&resumed, 2);
    assert_eq!(
        resumed.flight().unwrap().effects,
        ColourEffectsState::all_free(rules.effects.places)
    );
    let _ = live.advance_flight(finished()).unwrap();
    assert_eq!(resumed.video(), live.video());
}

fn begin_label(
    steps: Vec<Step<types::program::clip::Clip<Keystroke>>>,
) -> crate::production::Production {
    use crate::production::{Production, flight_admission};
    use scenes::flight::state::FlightStage;
    let initial = waiting_owners();
    let pose = render::plane::PlanePose {
        zoom: PlaneZoom::new(8192).unwrap(),
        ..render::plane::PlanePose::CLEARED
    };
    let journey = Journey {
        stage: Stage::Flight(State {
            stage: FlightStage::FlyingAway,
            pose,
            ..State::begins()
        }),
        ..initial.journey
    };
    let owners = flight_admission::Continuation { journey, ..initial };
    let art = Scene {
        label: Program(steps),
        ..scene()
    };
    let mut run = Production::seed_flight(
        owners,
        crate::production::played::tests::clock(),
        checkpoint_content(art, flight_admission::Rules::REFERENCE),
    )
    .unwrap();
    dirty_station_map(&mut run);
    run
}

fn dirty_station_map(run: &mut crate::production::Production) {
    let video = run.flight_video_mut().unwrap();
    video
        .memory
        .vram
        .as_mut_slice()
        .get_mut(0x5bff..0x6001)
        .unwrap()
        .fill(0xace);
}

fn station_page(run: &crate::production::Production) -> &[u16] {
    run.video()
        .unwrap()
        .memory
        .vram
        .as_slice()
        .get(0x5bff..0x6001)
        .unwrap()
}

#[test]
fn station_entry_clears_the_label_even_without_a_first_letter() {
    use types::program::clip::show;
    for steps in [
        Vec::from([Step::End]),
        Vec::from([show(Keystroke::Pause, Frames::ONE), Step::End]),
    ] {
        let mut run = begin_label(steps);
        let _ = run.advance_flight(finished()).unwrap();
        let page = station_page(&run);
        assert_eq!(page.first(), Some(&0xace));
        assert_eq!(page.get(1..961), Some([0; 960].as_slice()));
        assert_eq!(page.get(961..), Some([0xace; 65].as_slice()));
    }
}

fn station_show(column: u16, row: u16) -> Step<types::program::clip::Clip<Keystroke>> {
    use scenes::flight::state::{LabelPlace, TypedLetter};
    types::program::clip::show(
        Keystroke::Letter(TypedLetter {
            letter: 'Q',
            place: LabelPlace { column, row },
        }),
        Frames::ONE,
    )
}

#[test]
fn station_entry_and_later_letters_restore_on_both_sides_of_a_hold() {
    let mut live = begin_label(Vec::from([
        station_show(31, 29),
        station_show(0, 0),
        Step::End,
    ]));
    let before = live.save().unwrap();
    let mut held = live.restore_from(&before).unwrap();
    let empty = types::Set::default();
    let unsupported = cut(FrameEnd::TwoFinished([empty, empty]));
    assert_eq!(
        held.advance_flight(unsupported).err(),
        Some(crate::production::flight_admission::AdvanceFault::Journey(
            Fault::Opening(flow::modes::OpeningCutRefusal::TimingCoverage)
        ))
    );
    assert_eq!(held.save().unwrap(), before);
    let _ = held.advance_flight(cut(FrameEnd::NoneFinished)).unwrap();
    assert_eq!(station_page(&held), station_page(&live));
    let mut resumed = held.restore_from(&held.save().unwrap()).unwrap();
    let release = Cut {
        work: session::modes::WorkStart::Continues,
        ..finished()
    };
    let _ = resumed.advance_flight(release).unwrap();
    let _ = live.advance_flight(finished()).unwrap();
    assert_eq!(station_page(&resumed), station_page(&live));
    let mut expected = [0xace; 1026];
    expected.get_mut(1..961).unwrap().fill(0);
    expected.get_mut(960..961).unwrap().fill(0xad33);
    assert_eq!(station_page(&resumed), expected);
    let mut next = live.restore_from(&resumed.save().unwrap()).unwrap();
    let _ = next.advance_flight(cut(FrameEnd::NoneFinished)).unwrap();
    assert_eq!(station_page(&next), expected);
    let mut continued = next.restore_from(&next.save().unwrap()).unwrap();
    let _ = continued.advance_flight(release).unwrap();
    expected.get_mut(1..2).unwrap().fill(0xad33);
    assert_eq!(station_page(&continued), expected);
}

#[test]
fn station_letter_outside_the_label_refuses_the_whole_entry() {
    use crate::exact::art::VideoFault;
    use crate::production::flight_admission::AdvanceFault;
    for (column, row) in [(32, 0), (0, 30)] {
        let mut run = begin_label(Vec::from([station_show(column, row), Step::End]));
        let before = run.save().unwrap();
        assert_eq!(
            run.advance_flight(finished()).err(),
            Some(AdvanceFault::Picture(VideoFault::OutsideVram))
        );
        assert_eq!(run.save().unwrap(), before);
    }
}

fn replace_flight_output(run: &mut crate::production::Production) {
    let video = run.flight_video_mut().unwrap();
    let test_palette = render::Palette(std::array::repeat(render::Colour::from_channels([24; 3])));
    video.batch.stage_palette(&test_palette);
    video.upload_cgram();
    let mut image = crate::state::video::Oam::default();
    image.high.fill(u8::MAX);
    image.low.fill(crate::state::video::OamEntry {
        tile: 127,
        attributes: 73,
        ..Default::default()
    });
    video.batch.stage_oam(&image);
    video.upload_oam();
}

#[test]
fn published_bytes_cannot_supply_a_restored_flight_picture() {
    let mut live = at_the_turn(scene());
    let mut altered = live.restore_from(&live.save().unwrap()).unwrap();
    replace_flight_output(&mut altered);
    assert_ne!(live.video(), altered.video());
    let report = live.advance_flight(finished()).unwrap();
    assert_eq!(altered.advance_flight(finished()).unwrap(), report);
    assert_eq!(altered.flight(), live.flight());
    assert_eq!(altered.video(), live.video());
}

fn short_flight_arrival() -> crate::production::Production {
    use crate::production::flight_admission::Rules;
    let mut live = admit(
        scene(),
        Rules {
            sprites: budget::Rules {
                slots: budget::TableSize::new(16).unwrap(),
            },
            ..Rules::REFERENCE
        },
    );
    let _ = (0..1000)
        .map(|_| live.advance_flight(finished()).unwrap().scene.unwrap())
        .find(scenes::flight::FlightReport::has_arrived)
        .unwrap();
    let _ = live.advance_flight(cut(FrameEnd::NoneFinished)).unwrap();
    live
}

#[test]
fn a_wider_room_keeps_the_flight_tail_hidden_across_restore() {
    use crate::production::{RoomAdmission, played};
    let rooms = RoomAdmission::new(
        played::tests::sprite_budget::with_station_start(),
        played::tests::rules(),
    )
    .unwrap();
    let mut flight = short_flight_arrival();
    let expected = flight.video().unwrap().memory.oam;
    let mut altered = flight.restore_from(&flight.save().unwrap()).unwrap();
    replace_flight_output(&mut altered);
    rooms.after_flight(&mut flight).unwrap();
    rooms.after_flight(&mut altered).unwrap();
    assert_eq!(flight.played().unwrap(), altered.played().unwrap());
    let restored = altered.restore_from(&altered.save().unwrap()).unwrap();
    for run in [&flight, &altered, &restored] {
        let shown = run
            .room_snapshot()
            .unwrap()
            .video
            .sprite_tables
            .as_ref()
            .unwrap();
        assert_eq!(shown.prepared, shown.published);
        assert_eq!(shown.published.rules(), budget::Rules::REFERENCE);
        assert_eq!(
            crate::exact::sprites::table::encode(
                &shown.published,
                &crate::state::video::Oam::default()
            ),
            expected
        );
    }
}

#[test]
fn an_unencodable_room_leaves_the_outgoing_flight_intact() {
    use crate::production::{RoomAdmission, played};
    let rules = played::Rules {
        sprites: budget::Rules {
            slots: budget::TableSize::new(256).unwrap(),
        },
        ..played::tests::rules()
    };
    let rooms =
        RoomAdmission::new(played::tests::sprite_budget::with_station_start(), rules).unwrap();
    let mut flight = short_flight_arrival();
    let before = flight.save().unwrap();
    let error = rooms.after_flight(&mut flight).unwrap_err();
    assert_eq!(
        error,
        crate::production::AdmissionFault::Played(played::Fault::Sprites(
            crate::production::sprite_budget::Refusal::Unencodable(
                crate::exact::sprites::Unencodable::OutsideTheTable
            )
        ))
    );
    assert_eq!(flight.save().unwrap(), before);
}

#[test]
fn flight_and_progress_retry_and_resume_together() {
    use crate::production::{
        FrameInput, Production, ProductionFault, SceneFrame, System, Unsupported, flight_admission,
    };
    let rules = flight_admission::Rules::REFERENCE;
    let seed = admit(scene(), rules);
    let mut world = seed.scene_scope().unwrap().checkpoint();
    world.keep_progress(session::progress::Progress::default());
    let mut live = Production::admit_world(
        world,
        types::set_of([System::Scene, System::Progress]),
        seed.checkpoint_content(),
        crate::production::Rules {
            ceres_flight: Some(rules),
            ..Default::default()
        },
    )
    .unwrap();
    let before = live.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    assert_eq!(
        live.advance(reports.as_slice().into()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert_eq!(live.save().unwrap(), before);
    let input = FrameInput {
        scene: Some(SceneFrame::CeresFlight(finished())),
        progress: Some(&reports),
        ..FrameInput::default()
    };
    let turn = live.advance(input).unwrap();
    assert_eq!(turn.progress, Some(session::progress::Asked::Nothing));
    assert_eq!(live.progress().unwrap().zebetites.get(), 1);
    let mut restored = restored_production(&live.save().unwrap(), scene(), rules);
    let next = live.advance(input).unwrap();
    assert_eq!(restored.advance(input).unwrap(), next);
    assert_eq!(live, restored);
}
