//! Runs every vector of `scenarios/vectors/samus-intro-turns.toml` through the model, and
//! checks the catalogue against the spec entries the vectors name.

#[cfg(test)]
mod vectors {
    use core::num::Wrapping;

    use samus_intro_turns::{
        Behaviour, CATALOGUE, IntroTurnsState, PoseBodies, PoseHistory, control_turn,
    };
    use serde::Deserialize;
    use types::item_controls::ItemControls;
    use types::playback::{ScenePhase, TimelinePlace};
    use types::weapons::UpdateMode;
    use types::{
        Action, Aim, Body, Checked, Facing, Gun, Legs, Pair, Pose, Position, Radius, fixed,
    };

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct VectorFile {
        vector: Vec<Vector>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        id: String,
        #[expect(dead_code, reason = "the vector's provenance, read by no check")]
        source: String,
        entries: Vec<String>,
        before: Fields,
        inputs: Inputs,
        after: Fields,
        output: Option<Output>,
    }

    /// A State as a vector gives it; `pose` is samus-movement's, shown for context only.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
        pose: Option<PoseName>,
        radius: Option<[u16; 2]>,
        previous: Option<[u16; 4]>,
        old: Option<PoseName>,
        older: Option<PoseName>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Inputs {
        creation: Option<Creation>,
        made: Option<PoseName>,
        phase: Option<Phase>,
        entry_body: Option<[u16; 2]>,
        choice: Option<PoseName>,
        place: Option<PoseName>,
        placed_previous: Option<[u16; 4]>,
        turn: Option<bool>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Creation {
        centre: [u16; 4],
        radius: [u16; 2],
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Output {
        item_controls: ItemControls,
        weapons: Weapons,
    }

    #[derive(Clone, Copy, Deserialize)]
    enum Weapons {
        CannonAndShots,
        ShotsOnly,
    }

    impl Weapons {
        const fn mode(self) -> UpdateMode {
            match self {
                Self::CannonAndShots => UpdateMode::CannonAndShots,
                Self::ShotsOnly => UpdateMode::ShotsOnly,
            }
        }
    }

    #[derive(Clone, Copy, Deserialize)]
    enum PoseName {
        StandFront,
        StandLeft,
        LeftwardRun,
        FallLeft,
        RecoilLeft,
    }

    impl PoseName {
        const fn pose(self) -> Pose {
            let (action, facing) = match self {
                Self::StandFront => (Action::Still, Facing::Screen),
                Self::StandLeft => (Action::Still, Facing::Left),
                Self::LeftwardRun => (Action::Running, Facing::Left),
                Self::FallLeft => (Action::Falling, Facing::Left),
                Self::RecoilLeft => (Action::Recoiling, Facing::Left),
            };
            Pose {
                body: Body::Upright,
                action,
                facing,
                aim: Aim::Forward,
                gun: Gun::Stowed,
                legs: Legs::Together,
            }
        }
    }

    #[derive(Clone, Copy, Deserialize)]
    enum Phase {
        Off,
        Battle,
        Approach,
        Watch,
        BattleLocked,
        Released,
    }

    impl Phase {
        /// The scene phase, its timeline place left out as the vectors leave it.
        fn scene(self) -> ScenePhase {
            match self {
                Self::Off => ScenePhase::Off,
                Self::Battle => ScenePhase::Battle(TimelinePlace::at_start()),
                Self::Approach => ScenePhase::Approach(TimelinePlace::at_start()),
                Self::Watch => ScenePhase::Watch(TimelinePlace::at_start()),
                Self::BattleLocked => ScenePhase::BattleLocked,
                Self::Released => ScenePhase::Released,
            }
        }
    }

    /// The body content a vector gives: the radii for her pose at the turn's entry, and none for
    /// any other read. A turn that reads it without one fails.
    struct EntryBody(Option<[u16; 2]>);

    impl PoseBodies for EntryBody {
        fn radius(&self, _pose: Pose) -> Radius {
            radius(
                self.0
                    .expect("the turn read the body content, but the vector gives none"),
            )
        }
    }

    const fn radius([x, y]: [u16; 2]) -> Radius {
        Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        }
    }

    fn centre([x, x_fraction, y, y_fraction]: [u16; 4]) -> Position {
        Pair {
            x: fixed(Wrapping(x), x_fraction),
            y: fixed(Wrapping(y), y_fraction),
        }
    }

    /// A filler for a part of the State a vector leaves out, which none of its checks reads.
    const UNGIVEN_RADIUS: [u16; 2] = [0, 0];
    const UNGIVEN_CENTRE: [u16; 4] = [0, 0, 0, 0];

    fn state_before(before: &Fields, id: &str) -> IntroTurnsState {
        let pose = before
            .pose
            .unwrap_or_else(|| panic!("{id}: no pose before"));
        IntroTurnsState {
            radius: radius(before.radius.unwrap_or(UNGIVEN_RADIUS)),
            poses: PoseHistory {
                last: before.old.unwrap_or(pose).pose(),
                older: before.older.unwrap_or(pose).pose(),
            },
            previous_centre: centre(before.previous.unwrap_or(UNGIVEN_CENTRE)),
        }
    }

    /// A room start with no actor turn: only its placement applies.
    fn start_room(state: &mut IntroTurnsState, inputs: &Inputs, id: &str) {
        let placed = inputs.place.expect("a room start places her");
        let previous = inputs
            .placed_previous
            .unwrap_or_else(|| panic!("{id}: a room start hands a previous centre"));
        state.start_room(placed.pose(), centre(previous));
    }

    /// An actor turn: the body sample, the handoff's placement, the resolved choice, and the
    /// turn's answer.
    fn turn(state: &mut IntroTurnsState, vector: &Vector) {
        let inputs = &vector.inputs;
        let phase = inputs.phase.expect("a turn has a phase").scene();
        let entry_pose = vector.before.pose.expect("a turn has her pose at entry");
        state.sample_body(phase, entry_pose.pose(), &EntryBody(inputs.entry_body));
        for recorded in [inputs.place, inputs.choice].into_iter().flatten() {
            state.poses.remember(recorded.pose());
        }
        let answer = control_turn(phase);
        if let Some(output) = &vector.output {
            assert_eq!(answer.item_controls, output.item_controls, "{}", vector.id);
            assert_eq!(answer.weapons, output.weapons.mode(), "{}", vector.id);
        }
    }

    fn run(vector: &Vector) -> IntroTurnsState {
        let inputs = &vector.inputs;
        if let Some(creation) = &inputs.creation {
            let made = inputs.made.expect("a creation has the pose she is made in");
            return IntroTurnsState::created(
                centre(creation.centre),
                made.pose(),
                radius(creation.radius),
            );
        }
        let mut state = state_before(&vector.before, &vector.id);
        if inputs.turn == Some(false) {
            start_room(&mut state, inputs, &vector.id);
        } else {
            turn(&mut state, vector);
        }
        state
    }

    fn check_after(state: &IntroTurnsState, vector: &Vector) {
        let after = &vector.after;
        let id = &vector.id;
        if let Some(expected) = after.radius {
            assert_eq!(state.radius, radius(expected), "{id}: radius");
        }
        if let Some(expected) = after.previous {
            assert_eq!(state.previous_centre, centre(expected), "{id}: previous");
        }
        if let Some(expected) = after.old {
            assert_eq!(state.poses.last, expected.pose(), "{id}: old");
        }
        if let Some(expected) = after.older {
            assert_eq!(state.poses.older, expected.pose(), "{id}: older");
        }
    }

    fn vectors() -> Vec<Vector> {
        let text = vector_file::read("samus-intro-turns").unwrap();
        toml::from_str::<VectorFile>(&text).unwrap().vector
    }

    /// The catalogue entry a vector names, by its id.
    fn entry(name: &str) -> Option<&'static Behaviour> {
        CATALOGUE
            .iter()
            .find(|behaviour| format!("{:?}", behaviour.id) == name)
    }

    #[test]
    fn every_vector_passes() {
        let vectors = vectors();
        assert!(!vectors.is_empty());
        for vector in &vectors {
            check_after(&run(vector), vector);
        }
    }

    #[test]
    fn every_vector_names_catalogue_entries() {
        for vector in vectors() {
            for name in &vector.entries {
                assert!(entry(name).is_some(), "{}: unknown entry {name}", vector.id);
            }
        }
    }

    #[test]
    fn every_entry_checked_by_vectors_has_one() {
        let vectors = vectors();
        for behaviour in CATALOGUE
            .iter()
            .filter(|behaviour| behaviour.checked == Checked::ByVectors)
        {
            let name = format!("{:?}", behaviour.id);
            assert!(
                vectors.iter().any(|vector| vector.entries.contains(&name)),
                "{name} has no vector"
            );
        }
    }
}
