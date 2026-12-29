use super::super::{Continuation, seeded};
use crate::replay::{played, result::Outcome};
use game::production::flight_admission::RoomGoal;
use game::production::flight_admission::{self, CheckpointContent};
use game::production::played::flight::Stage;
use game::production::{Production, ProductionRules, RoomAdmission, SceneContent};
use game::state::video::{NmiBatch, Video, VideoMemory};
use render::{Colour, Palette, RowColours, SeenColours, TileColours, light::ScreenLight};
use std::sync::Arc;

const BEAM: usize = 225;
const FIRST_UNFILLED: usize = 145;
const SECOND_UNFILLED: usize = 177;
const UNFILLED: [usize; 2] = [FIRST_UNFILLED, SECOND_UNFILLED];
const LOADED: usize = 1;

fn colour(value: u16) -> Colour {
    Colour::new(value).unwrap()
}

#[derive(Debug, PartialEq, Eq)]
struct ArrivalColours {
    beam: Colour,
    first_retained: Colour,
    second_retained: Colour,
    loaded: Colour,
}

fn visible_colour(
    palette: &[game::state::video::CgramWord; game::state::video::CGRAM_COLOURS],
    slot: usize,
) -> Colour {
    let &game::state::video::CgramWord(bits) = palette.get(slot).unwrap();
    colour(bits)
}

fn picture(video: &game::state::video::Video) -> ArrivalColours {
    assert_eq!(
        game::exact::light::read(&video.committed),
        Some(ScreenLight::FULL)
    );
    let palette = &video.memory.cgram;
    ArrivalColours {
        beam: visible_colour(palette, BEAM),
        first_retained: visible_colour(palette, FIRST_UNFILLED),
        second_retained: visible_colour(palette, SECOND_UNFILLED),
        loaded: visible_colour(palette, LOADED),
    }
}

fn prepare(rooms: &RoomAdmission, loaded: Colour) -> RoomAdmission {
    let content = rooms.content().clone();
    let mut plans = content.loader.into_plans();
    for tileset in plans.tilesets.values_mut() {
        let TileColours([RowColours(first_row), ..]) = &mut tileset.colours;
        first_row[1] = loaded;
    }
    for SeenColours(colours) in plans.her.beams.colours_mut() {
        colours[0] = colour(21);
    }
    RoomAdmission::new(
        game::production::played::Content {
            loader: plans.prepare(),
            ..content
        },
        rooms.rules().clone(),
    )
    .unwrap()
}

fn arrival_seed(seed: Continuation, goal: RoomGoal) -> Continuation {
    let owners = seed.owners;
    let mut journey = owners.journey;
    journey.stage = Stage::Arrival(ScreenLight::FULL);
    Continuation {
        owners: flight_admission::Continuation {
            journey,
            goal,
            ..owners
        },
        ..seed
    }
}

fn enter(
    seed: &oracle_record::FrameRecord,
    assets: &Arc<CheckpointContent>,
    goal: RoomGoal,
    outgoing: Colour,
) -> Result<Production, Outcome> {
    let start = arrival_seed(seeded(seed)?, goal);
    let initial = Video::default();
    let pending = initial.batch;
    let memory = initial.memory;
    let cgram = game::exact::encode::colours::palette(&Palette(std::array::repeat(outgoing)));
    let mut video = Video {
        batch: NmiBatch { cgram, ..pending },
        memory: VideoMemory { cgram, ..memory },
        ..initial
    };
    game::exact::light::write(&mut video.batch.registers, ScreenLight::FULL);
    video.commit_registers();
    let world = game::State {
        mode: Some(game::ModeState::CeresFlight(Box::new(start.owners))),
        video: Some(Box::new(video).into()),
        frame_clock: Some(start.frame),
        ..game::State::default()
    };
    let flight = Production::admit_scene_state(
        world,
        SceneContent::CeresFlight(assets.clone()),
        ProductionRules {
            ceres_flight: Some(assets.rules()),
            ..ProductionRules::default()
        },
    )
    .unwrap();
    Ok(flight.restore_from(&flight.save().unwrap()).unwrap())
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn a_new_file_supplies_the_room_goal_and_resumes_in_a_fresh_receiver() -> Result<(), Outcome> {
    const ROW: &str = "any-power-on";
    let fixture = played::tests::RoomFixture::load()?;
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources)?;
    let mut movie = played::open_rows(&sources, &lock, ROW)?;
    for cut in [568, 7512, 8314, 8315, 8506, 8507, 10_769, 13_311] {
        let _ = movie.samples.insert(cut, None);
    }
    let result = played::power_on::play(&mut movie, &sources.rom, ROW, 0..=13_311)?;
    assert_eq!(result.stop, played::Stop::End);
    assert_eq!(result.held, 13_311);
    let mut fresh = played::tests::check_receivers(&fixture, &movie)?;

    let outgoing = movie.samples[&8315]
        .as_ref()
        .unwrap()
        .outgoing
        .as_ref()
        .unwrap();
    assert_eq!(outgoing.flight().unwrap().goal, RoomGoal::Fresh);
    let (mut source, mut rows, previous) = fixture.start("any-ceres-arrival", 0)?;
    let dark: [Colour; 2] = std::array::repeat(colour(0));
    let room = played::room(&fresh)?;
    assert_eq!(UNFILLED.map(|slot| room.state.palette.target.0[slot]), dark);
    let controller = played::seed_controller(&previous)?;
    rows.replay(
        played::rows::Playback::new(previous, controller, 1..=192),
        (),
        |(), turn, _| {
            advance_fresh(&mut source, &mut fresh, &turn)?;
            if turn.cut == 191 {
                let held = &movie.samples[&8506].as_ref().unwrap().saved;
                fresh = reload_pending(&fresh, held, &fixture);
            }
            Ok(())
        },
    )?;
    check_published_room(&fresh, &movie.samples, dark)
}

fn advance_fresh(
    source: &mut played::Run<'_>,
    fresh: &mut Production,
    turn: &played::rows::Turn<'_>,
) -> Result<(), Outcome> {
    source.production = fresh.clone();
    let passing = source.room_work(turn)?;
    let input = game::production::SceneFrame::Station {
        pad: turn.controller.pad(),
        passing: &passing,
    };
    let _ = fresh.advance(input.into()).unwrap();
    Ok(())
}

fn reload_pending(
    fresh: &Production,
    held: &game::production::SavedProduction,
    fixture: &played::tests::RoomFixture,
) -> Production {
    assert_eq!(fresh.save().unwrap(), *held, "pending room");
    Production::start(
        &fixture.content.assets,
        game::production::played::front_end::Rules::REFERENCE,
    )
    .unwrap()
    .restore_from(held)
    .unwrap()
}

fn check_published_room(
    fresh: &Production,
    samples: &std::collections::BTreeMap<u64, Option<played::tests::Handoff>>,
    dark: [Colour; 2],
) -> Result<(), Outcome> {
    let ready = played::room(fresh)?;
    assert_ne!(
        ready.state.arrival.room_preparation(),
        types::RoomPreparation::Preparing
    );
    assert_eq!(
        UNFILLED.map(|slot| ready.state.palette.current.0[slot]),
        dark
    );
    assert_eq!(
        UNFILLED.map(|slot| colour(ready.video.video.memory.cgram[slot].0)),
        dark
    );
    assert_eq!(
        fresh.save().unwrap(),
        samples[&8507].as_ref().unwrap().saved,
        "published room"
    );
    Ok(())
}

struct ArrivalPictures {
    held: ArrivalColours,
    ready: ArrivalColours,
}

#[test]
#[ignore = "pinned record cache and player ROM"]
fn arrival_holds_the_outgoing_picture_until_the_room_is_ready() -> Result<(), Outcome> {
    let sources = played::tests::sources();
    let lock = played::read_lock(&sources)?;
    let flight = played::open_rows(&sources, &lock, "any-fly-to-ceres")?.record(0)?;
    let fixture = played::tests::RoomFixture::load()?;
    let assets = CheckpointContent::from_cartridge(
        &fixture.content.assets,
        crate::replay::music_request::bank()?,
    );
    let arrival = ArrivalReplay {
        fixture,
        flight,
        assets,
    };
    for case in [
        ArrivalCase::new(RoomGoal::Fresh, 3, 7, [0, 0]),
        ArrivalCase::new(scoped_goal(9), 3, 7, [9, 11]),
        ArrivalCase::new(scoped_goal(9), 4, 7, [9, 11]),
        ArrivalCase::new(scoped_goal(10), 3, 7, [10, 11]),
        ArrivalCase::new(scoped_goal(9), 3, 8, [9, 11]),
    ] {
        arrival.check(case)?;
    }
    Ok(())
}

fn scoped_goal(first: u16) -> RoomGoal {
    let colours = (0..render::PALETTE_SLOTS)
        .map(|slot| match slot {
            FIRST_UNFILLED => colour(first),
            SECOND_UNFILLED => colour(11),
            _ => colour(16),
        })
        .collect::<Vec<Colour>>();
    RoomGoal::Seeded(Box::new(Palette::try_from(colours).unwrap()))
}

struct ArrivalCase {
    goal: RoomGoal,
    outgoing: u16,
    loaded: u16,
    retained: [u16; 2],
}

impl ArrivalCase {
    const fn new(goal: RoomGoal, outgoing: u16, loaded: u16, retained: [u16; 2]) -> Self {
        Self {
            goal,
            outgoing,
            loaded,
            retained,
        }
    }

    fn pictures(&self) -> ArrivalPictures {
        let outgoing_colour = colour(self.outgoing);
        let [left, right] = self.retained;
        ArrivalPictures {
            held: ArrivalColours {
                beam: outgoing_colour,
                first_retained: outgoing_colour,
                second_retained: outgoing_colour,
                loaded: outgoing_colour,
            },
            ready: ArrivalColours {
                beam: colour(21),
                first_retained: colour(left),
                second_retained: colour(right),
                loaded: colour(self.loaded),
            },
        }
    }
}

struct ArrivalReplay {
    fixture: played::tests::RoomFixture,
    flight: oracle_record::FrameRecord,
    assets: Arc<CheckpointContent>,
}

impl ArrivalReplay {
    fn check(&self, case: ArrivalCase) -> Result<(), Outcome> {
        let (mut run, mut rows, previous) = self.fixture.start("any-ceres-arrival", 0)?;
        run.played = prepare(&run.played, colour(case.loaded));
        self.check_seeded_flight(&run.played, case.goal.clone())?;

        let ArrivalPictures { held, ready } = case.pictures();
        run.production = enter(&self.flight, &self.assets, case.goal, colour(case.outgoing))?;
        run.played.after_flight(&mut run.production).unwrap();
        assert_eq!(
            run.production.station(),
            None,
            "run.production.station() must be None"
        );
        let initial = run.view()?;
        assert_eq!(picture(&initial.video.video), held);
        assert_eq!(initial.state.palette.current.0[BEAM], colour(21));
        let Palette(target) = &initial.state.palette.target;
        let observed_target = ArrivalColours {
            beam: target.get(BEAM).copied().unwrap(),
            first_retained: target.get(FIRST_UNFILLED).copied().unwrap(),
            second_retained: target.get(SECOND_UNFILLED).copied().unwrap(),
            loaded: target.get(LOADED).copied().unwrap(),
        };
        assert_eq!(observed_target, ready);
        check_room_picture(
            &mut run,
            &mut rows,
            previous,
            ArrivalPictures { held, ready },
        )
    }

    fn check_seeded_flight(&self, played: &RoomAdmission, goal: RoomGoal) -> Result<(), Outcome> {
        let start = arrival_seed(seeded(&self.flight)?, goal);
        let mut seeded =
            Production::seed_flight(start.owners, start.frame, self.assets.clone()).unwrap();
        played.after_flight(&mut seeded).unwrap();
        assert_eq!(seeded.station(), None, "seeded.station() must be None");
        assert_eq!(
            seeded
                .restore_from(&seeded.save().unwrap())
                .unwrap()
                .station(),
            None
        );
        Ok(())
    }
}

fn check_room_picture(
    run: &mut played::Run<'_>,
    rows: &mut played::rows::Rows<'_>,
    previous: oracle_record::FrameRecord,
    ArrivalPictures { held, ready }: ArrivalPictures,
) -> Result<(), Outcome> {
    let controller = played::seed_controller(&previous)?;
    rows.replay(
        played::rows::Playback::new(previous, controller, 1..=192),
        (),
        |(), turn, _| {
            let cut = turn.cut;
            let passing = run.room_work(&turn)?;
            let inputs = run.room_inputs(&turn, &rooms::doors::Doors::Play)?;
            let hud = played::hud::frame(&run.room.as_ref().unwrap().hud, turn.controller);
            let _ = run.advance_room(
                game::production::played::Frame {
                    inputs: &inputs,
                    hud: &hud,
                    passing: &passing,
                },
                &turn,
            )?;
            if cut == 191 {
                run.production = run.decode_room(cut)?;
            }
            let live = run.view()?;
            assert_eq!(live.state.arrival.preparing(), cut < 192);
            assert_eq!(
                &picture(&live.video.video),
                if cut < 192 { &held } else { &ready },
                "cut {cut}"
            );
            Ok(())
        },
    )
}
