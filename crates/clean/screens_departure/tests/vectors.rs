//! Runs every vector of the departure's vector file through the model. Each vector's keys are
//! read strictly: a key the test doesn't know fails it.

#[cfg(test)]
mod vectors {
    use enum_map::Enum;
    use screens_departure::{
        BehaviourId, CarriedDestination, Cut, CutEnd, CutTaken, DepartureScene, DepartureState,
        EntryDoor, FlightDestination, FlightStart, InheritedRun, LoadAsk, LoadOpening, LoadStage,
        LoaderWork, NextCut, RandomDraw, SceneReport, StationCuts, StationHandsOn, StationStage,
        behaviour, take_cut,
    };
    use serde::Deserialize;
    use types::ceres_blackout::FinishedPasses;
    use types::colour_effects::ColourEffectRef;
    use types::colour_effects::{ColourEffectsState, Place, RunningEffect};
    use types::zebes::SubtitleChoice;
    use types::{Checked, Colour, DoorwayId, PALETTE_SLOTS, Palette, WholeEnergy};

    /// The test's stand-in for her Health: her whole energy alone.
    type Health = WholeEnergy;

    /// Which scene a value comes from: the test names the sprites the station hands on by it.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum Origin {
        Station,
    }

    type Taken = CutTaken<Health, Origin>;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        vector: Vec<Vector>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        id: String,
        #[expect(
            dead_code,
            reason = "the source documents the vector; the test doesn't read it"
        )]
        source: String,
        entries: Vec<BehaviourName>,
        before: Before,
        takes: Vec<Take>,
        after: After,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Enum)]
    enum BehaviourName {
        SceneTakesTheCut,
        CinematicRandomDraws,
        EntryDoorForgotten,
    }

    impl BehaviourName {
        const fn id(self) -> BehaviourId {
            match self {
                Self::SceneTakesTheCut => BehaviourId::SceneTakesTheCut,
                Self::CinematicRandomDraws => BehaviourId::CinematicRandomDraws,
                Self::EntryDoorForgotten => BehaviourId::EntryDoorForgotten,
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum SceneName {
        Station,
        Flight,
        Loading,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum DoorName {
        Entered,
        None,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum DestinationName {
        LandingSite,
        BackToCeres,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum StageName {
        Dark,
        Setup,
        Running,
        HandedOff,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum LoaderName {
        Open,
        Continue,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum TurnName {
        Station,
        Flight,
        LoaderOpens,
        LoaderContinues,
        Refused,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
    enum PlacesName {
        LightInPlace3,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Before {
        scene: SceneName,
        first: Option<bool>,
        new_work: Option<bool>,
        door: Option<DoorName>,
        destination: Option<DestinationName>,
        load_opened: Option<bool>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Take {
        finished: Option<bool>,
        station: Option<StageName>,
        load_asked: Option<bool>,
        hands_on: Option<HandsOn>,
        loader: Option<LoaderName>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct HandsOn {
        finished: u16,
        energy: u16,
        capacity: u16,
        subtitles: SubtitleChoice,
        places: Option<PlacesName>,
        destination: DestinationName,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FlightExpected {
        finished: u16,
        energy: u16,
        capacity: u16,
        subtitles: SubtitleChoice,
        places: Option<PlacesName>,
        destination: DestinationName,
        colours: Origin,
        sprites: Origin,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct OpenedFor {
        destination: DestinationName,
        door: DoorName,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct After {
        scene: Option<SceneName>,
        first: Option<bool>,
        new_work: Option<bool>,
        door: Option<DoorName>,
        destination: Option<DestinationName>,
        load_opened: Option<bool>,
        draws: usize,
        turns: Vec<TurnName>,
        flight: Option<FlightExpected>,
        opened_for: Option<OpenedFor>,
    }

    /// The doorway the test invents for the door she entered by.
    const ENTERED_BY: DoorwayId = DoorwayId(7);
    /// The colour the test invents for the station's last palette.
    const STATION_COLOUR: u16 = 0x1234;
    /// The colour effect the test invents for the navigation light.
    const NAVIGATION_LIGHT: ColourEffectRef = ColourEffectRef(3);

    const fn door(name: DoorName) -> EntryDoor {
        match name {
            DoorName::Entered => EntryDoor::Entered(ENTERED_BY),
            DoorName::None => EntryDoor::NoDoor,
        }
    }

    fn door_name(door: EntryDoor) -> DoorName {
        match door {
            EntryDoor::Entered(doorway) => {
                assert_eq!(doorway, ENTERED_BY);
                DoorName::Entered
            }
            EntryDoor::NoDoor => DoorName::None,
        }
    }

    fn carried(name: DestinationName) -> CarriedDestination {
        match name {
            DestinationName::LandingSite => CarriedDestination::LandingSite,
            DestinationName::BackToCeres => panic!("only the Landing Site can be carried"),
        }
    }

    const fn destination_name(destination: CarriedDestination) -> DestinationName {
        match destination {
            CarriedDestination::LandingSite => DestinationName::LandingSite,
        }
    }

    const fn next_cut(new_work: bool) -> NextCut {
        if new_work {
            NextCut::BeginsNewWork
        } else {
            NextCut::ContinuesWork
        }
    }

    fn before_state(before: &Before) -> DepartureState {
        let destination = carried(before.destination.unwrap_or(DestinationName::LandingSite));
        let scene = match before.scene {
            SceneName::Station => DepartureScene::Station(if before.first.unwrap_or(false) {
                StationCuts::FirstToCome
            } else {
                StationCuts::Underway
            }),
            SceneName::Flight => DepartureScene::Flight(destination),
            SceneName::Loading => DepartureScene::Loading {
                destination,
                load: if before.load_opened.unwrap_or(false) {
                    LoadStage::Opened
                } else {
                    LoadStage::Waiting
                },
            },
        };
        DepartureState {
            scene,
            next_cut: next_cut(before.new_work.unwrap_or(true)),
            entry_door: door(before.door.unwrap_or(DoorName::Entered)),
        }
    }

    const fn station_palette() -> Palette {
        Palette([Colour::new(STATION_COLOUR).expect("a colour"); PALETTE_SLOTS])
    }

    /// The places the departure's vectors carry: three, as the light's own case holds them.
    const THREE_PLACES: std::num::NonZeroU8 = std::num::NonZeroU8::new(3).expect("three places");

    fn places(name: Option<PlacesName>) -> ColourEffectsState {
        match name {
            None => ColourEffectsState::all_free(THREE_PLACES),
            Some(PlacesName::LightInPlace3) => ColourEffectsState {
                places: vec![
                    Place::Free,
                    Place::Free,
                    Place::Running(RunningEffect {
                        effect: NAVIGATION_LIGHT,
                        samples_shown: 0,
                        frames_left: 0,
                    }),
                ],
            },
        }
    }

    const fn energy(count: u16) -> WholeEnergy {
        WholeEnergy::new(count).expect("a whole-energy count")
    }

    fn hands_on(values: &HandsOn) -> StationHandsOn<Health, Origin> {
        StationHandsOn {
            run: InheritedRun {
                finished: FinishedPasses(values.finished),
                health: energy(values.energy),
                capacity: energy(values.capacity),
                subtitles: values.subtitles,
                palette: Box::new(station_palette()),
                sprites: Origin::Station,
                places: places(values.places),
            },
            destination: match values.destination {
                DestinationName::LandingSite => FlightDestination::LandingSite,
                DestinationName::BackToCeres => FlightDestination::BackToCeres,
            },
        }
    }

    fn cut(take: &Take) -> Cut<Health, Origin> {
        if let Some(loader) = take.loader {
            assert!(
                take.finished.is_none() && take.station.is_none(),
                "a loader's cut"
            );
            return Cut::Loader(match loader {
                LoaderName::Open => LoaderWork::Open,
                LoaderName::Continue => LoaderWork::Continue,
            });
        }
        let end = if take.finished.expect("a scene cut says whether it finished") {
            CutEnd::Finished
        } else {
            CutEnd::Unfinished
        };
        Cut::Scene(end, report(take))
    }

    fn report(take: &Take) -> SceneReport<Health, Origin> {
        let stage = |stage| {
            assert!(take.hands_on.is_none(), "only a hand-off hands on");
            SceneReport::Station(stage)
        };
        match take.station {
            None => SceneReport::Flight(if take.load_asked.unwrap_or(false) {
                LoadAsk::Asked
            } else {
                LoadAsk::NotAsked
            }),
            Some(StageName::Dark) => stage(StationStage::Dark),
            Some(StageName::Setup) => stage(StationStage::Setup),
            Some(StageName::Running) => stage(StationStage::Running),
            Some(StageName::HandedOff) => SceneReport::HandedOff(hands_on(
                take.hands_on.as_ref().expect("a hand-off's values"),
            )),
        }
    }

    const fn turn_name(taken: &Taken) -> TurnName {
        match taken {
            CutTaken::Station(_) => TurnName::Station,
            CutTaken::FlightStarts(..) | CutTaken::Flight(_) => TurnName::Flight,
            CutTaken::LoaderOpens(_) => TurnName::LoaderOpens,
            CutTaken::LoaderContinues => TurnName::LoaderContinues,
            CutTaken::Refused => TurnName::Refused,
        }
    }

    const fn draw(taken: &Taken) -> Option<RandomDraw> {
        match taken {
            CutTaken::Station(draw) | CutTaken::Flight(draw) | CutTaken::FlightStarts(_, draw) => {
                Some(*draw)
            }
            CutTaken::LoaderOpens(_) | CutTaken::LoaderContinues | CutTaken::Refused => None,
        }
    }

    const fn scene_name(scene: DepartureScene) -> SceneName {
        match scene {
            DepartureScene::Station(_) => SceneName::Station,
            DepartureScene::Flight(_) => SceneName::Flight,
            DepartureScene::Loading { .. } => SceneName::Loading,
        }
    }

    const fn kept_destination(scene: DepartureScene) -> Option<DestinationName> {
        match scene {
            DepartureScene::Station(_) => None,
            DepartureScene::Flight(destination) | DepartureScene::Loading { destination, .. } => {
                Some(destination_name(destination))
            }
        }
    }

    fn check_state(id: &str, after: &After, state: DepartureState) {
        if let Some(scene) = after.scene {
            assert_eq!(scene_name(state.scene), scene, "{id}: scene");
        }
        if let Some(first) = after.first {
            let DepartureScene::Station(cuts) = state.scene else {
                panic!("{id}: first is the station's");
            };
            assert_eq!(cuts == StationCuts::FirstToCome, first, "{id}: first");
        }
        if let Some(new_work) = after.new_work {
            assert_eq!(state.next_cut, next_cut(new_work), "{id}: new_work");
        }
        if let Some(door) = after.door {
            assert_eq!(door_name(state.entry_door), door, "{id}: door");
        }
        if let Some(destination) = after.destination {
            assert_eq!(
                kept_destination(state.scene),
                Some(destination),
                "{id}: destination"
            );
        }
        if let Some(opened) = after.load_opened {
            let open = matches!(
                state.scene,
                DepartureScene::Loading {
                    load: LoadStage::Opened,
                    ..
                }
            );
            assert_eq!(open, opened, "{id}: load_opened");
        }
    }

    fn check_flight(id: &str, expected: &FlightExpected, start: &FlightStart<Health, Origin>) {
        let run = &start.run;
        assert_eq!(
            run.finished,
            FinishedPasses(expected.finished),
            "{id}: finished"
        );
        assert_eq!(run.health, energy(expected.energy), "{id}: energy");
        assert_eq!(run.capacity, energy(expected.capacity), "{id}: capacity");
        assert_eq!(run.subtitles, expected.subtitles, "{id}: subtitles");
        assert_eq!(run.places, places(expected.places), "{id}: places");
        assert_eq!(
            destination_name(start.destination),
            expected.destination,
            "{id}: destination"
        );
        assert_eq!(expected.colours, Origin::Station, "{id}: colours");
        assert_eq!(*run.palette, station_palette(), "{id}: colours");
        assert_eq!(run.sprites, expected.sprites, "{id}: sprites");
    }

    fn check_opening(id: &str, expected: &OpenedFor, opening: LoadOpening) {
        assert_eq!(
            destination_name(opening.destination),
            expected.destination,
            "{id}: opened_for"
        );
        assert_eq!(
            door_name(opening.entry_door),
            expected.door,
            "{id}: opened_for door"
        );
    }

    fn check_outcomes(id: &str, after: &After, taken: &[Taken]) {
        let turns: Vec<TurnName> = taken.iter().map(turn_name).collect();
        assert_eq!(turns, after.turns, "{id}: turns");
        let draws = taken
            .iter()
            .filter(|cut| draw(cut) == Some(RandomDraw::Drawn))
            .count();
        assert_eq!(draws, after.draws, "{id}: draws");
        let starts: Vec<_> = taken
            .iter()
            .filter_map(|cut| match cut {
                CutTaken::FlightStarts(start, _) => Some(start),
                CutTaken::Station(_)
                | CutTaken::Flight(_)
                | CutTaken::LoaderOpens(_)
                | CutTaken::LoaderContinues
                | CutTaken::Refused => None,
            })
            .collect();
        if let Some(expected) = &after.flight {
            assert_eq!(starts.len(), 1, "{id}: one flight start");
            check_flight(id, expected, starts[0]);
        }
        if let Some(expected) = &after.opened_for {
            let opening = taken.iter().find_map(|cut| match cut {
                CutTaken::LoaderOpens(opening) => Some(opening),
                CutTaken::Station(_)
                | CutTaken::Flight(_)
                | CutTaken::FlightStarts(..)
                | CutTaken::LoaderContinues
                | CutTaken::Refused => None,
            });
            check_opening(id, expected, *opening.expect("the load opened"));
        }
    }

    fn vectors() -> Vec<Vector> {
        let text = vector_file::read("screens-departure").expect("the vector file");
        toml::from_str::<File>(&text).expect("vectors").vector
    }

    #[test]
    fn every_vector_passes() {
        for vector in vectors() {
            let mut state = before_state(&vector.before);
            let taken: Vec<Taken> = vector
                .takes
                .iter()
                .map(|take| take_cut(&mut state, cut(take)))
                .collect();
            check_state(&vector.id, &vector.after, state);
            check_outcomes(&vector.id, &vector.after, &taken);
        }
    }

    #[test]
    fn every_behaviour_checked_by_vectors_has_a_vector() {
        let vectors = vectors();
        for index in 0..enum_map::enum_len::<BehaviourName>() {
            let name = BehaviourName::from_usize(index);
            let entry = behaviour(name.id());
            assert_eq!(entry.id, name.id(), "the catalogue's row names its entry");
            if entry.checked == Checked::ByVectors {
                assert!(
                    vectors.iter().any(|vector| vector.entries.contains(&name)),
                    "{:?} has a vector",
                    entry.id
                );
            }
        }
    }

    #[test]
    fn the_catalogue_matches_the_spec_one_for_one() {
        assert_eq!(
            enum_map::enum_len::<BehaviourName>(),
            enum_map::enum_len::<BehaviourId>()
        );
    }
}
