//! Runs every vector of `scenarios/vectors/world-camera.toml` through the model, and checks that every
//! catalogue entry checked by vectors has one, from the code and the vector file alone. The checks
//! that compare the catalogue with the spec are in the `spec` integration-test target.
//!
//! The file is read with `toml` into the shape its header defines, declared once below. Every
//! table of it refuses a key the shape doesn't give, and every name in it (a source, a spec entry,
//! a screen's character, a facing, a lead setting) is one the shape knows, so anything else fails the read. The shape is then turned into the model's own types.

#[cfg(test)]
mod tests {
    use core::num;

    use serde::Deserialize;
    use types::{
        Checked, Facing, Fixed, Pair, Parts, PlacementY, ScreenKind, VerticalFraction, fixed,
    };
    use world_camera::{
        CATALOGUE, Camera, Frame, Heights, LeadChanges, LeadSetting, Leads, Motion, MotionOutputs,
        Reading, RememberedPosition, Room, RoomError, Rules, Samus, TurnsRound, ViewPosition,
    };

    /// The file: its `[[vector]]` tables.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct VectorFile {
        vector: Vec<Vector>,
        #[serde(default)]
        distance_vector: Vec<DistanceVector>,
        #[serde(default)]
        lead_vector: Vec<LeadVector>,
    }

    /// One frame of the camera, from its state at the frame's start to its state at the end.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        id: String,
        source: Source,
        entries: Vec<Entry>,
        room: RoomShape,
        #[serde(default)]
        lead: Lead,
        #[serde(default)]
        lead_set: Option<Lead>,
        #[serde(default)]
        time_stopped: bool,
        before: State,
        samus: SamusShape,
        after: State,
        #[serde(default)]
        rules: AdjustedRules,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct AdjustedRules {
        extra: Option<Ps>,
        ahead: Option<[u16; 2]>,
        push: Option<u16>,
        margin: Option<u16>,
    }

    impl AdjustedRules {
        fn rules(self) -> Rules {
            let mut rules = Rules::REFERENCE;
            if let Some(extra) = self.extra {
                rules.extra = extra.0;
            }
            if let Some([right, left]) = self.ahead {
                rules.ahead = Leads {
                    right: num::Wrapping(right),
                    left: num::Wrapping(left),
                };
            }
            if let Some(push) = self.push {
                rules.push = num::Wrapping(push);
            }
            if let Some(margin) = self.margin {
                rules.margin = num::Wrapping(margin);
            }
            rules
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct DistanceVector {
        id: String,
        source: Source,
        entries: Vec<Entry>,
        row: Option<String>,
        frame: Option<u32>,
        operation: Operation,
        before: u16,
        after: u16,
        samus_y: Option<Ps>,
        seen_y: Option<Ps>,
        placed: Option<u16>,
    }

    /// One frame's changes to the lead setting, compared on the lead setting alone.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct LeadVector {
        id: String,
        source: Source,
        entries: Vec<Entry>,
        before: Lead,
        #[serde(default)]
        room_built: bool,
        #[serde(default)]
        lead_set: Option<Lead>,
        after: Lead,
    }

    #[derive(Deserialize)]
    enum Operation {
        Follow,
        Retain,
        Initialize,
    }

    /// Where a vector comes from: constructed frames or recorded receipts.
    #[derive(Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Source {
        Constructed,
        Recorded,
    }

    /// A spec entry a vector exercises, by its name in the catalogue.
    #[derive(Deserialize)]
    #[serde(try_from = "String")]
    struct Entry(String);

    impl TryFrom<String> for Entry {
        type Error = String;

        fn try_from(name: String) -> Result<Self, String> {
            if CATALOGUE.iter().any(|b| format!("{:?}", b.id) == name) {
                Ok(Self(name))
            } else {
                Err(format!("a vector names {name}, no catalogue entry"))
            }
        }
    }

    /// The room: its rows of screens, the run below them, and its aim heights.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RoomShape {
        screens: Vec<Screens>,
        #[serde(default)]
        below: Option<Screens>,
        heights: [u16; 2],
    }

    /// A string of screens, one character a screen: "C" Closed, "O" Open, "S" Short.
    #[derive(Deserialize)]
    #[serde(try_from = "String")]
    struct Screens(Vec<ScreenKind>);

    impl TryFrom<String> for Screens {
        type Error = String;

        fn try_from(screens: String) -> Result<Self, String> {
            screens
                .chars()
                .map(|c| match c {
                    'C' => Ok(ScreenKind::Closed),
                    'O' => Ok(ScreenKind::Open),
                    'S' => Ok(ScreenKind::Short),
                    other => Err(format!("unknown screen {other}")),
                })
                .collect::<Result<_, _>>()
                .map(Self)
        }
    }

    /// The lead setting; `Ahead` where a vector gives none.
    #[derive(Deserialize, Default, Clone, Copy)]
    enum Lead {
        #[default]
        Ahead,
        KeepLeft,
        KeepRight,
        Near,
    }

    impl Lead {
        const fn setting(self) -> LeadSetting {
            match self {
                Self::Ahead => LeadSetting::Ahead,
                Self::KeepLeft => LeadSetting::KeepLeft,
                Self::KeepRight => LeadSetting::KeepRight,
                Self::Near => LeadSetting::Near,
            }
        }
    }

    /// The camera at the frame's start or end: its view's top-left corner, and where it last saw
    /// her.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct State {
        camera: [Ps; 2],
        seen: [Ps; 2],
        #[serde(default)]
        vertical_fraction: u16,
        #[serde(default)]
        last: Option<Last>,
    }

    /// How the camera last read her: going backwards and rising.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Last {
        backwards: bool,
        rising: bool,
    }

    impl Last {
        const fn reading(self) -> Reading {
            Reading {
                backwards: self.backwards,
                rising: self.rising,
            }
        }
    }

    impl State {
        /// The camera in this state, with the lead setting `lead`; how it last read her is
        /// neither where the state gives none.
        fn camera(&self, lead: LeadSetting) -> Camera {
            Camera::restore(
                ViewPosition(pair(self.camera)),
                RememberedPosition(pair(self.seen)),
                VerticalFraction(self.vertical_fraction),
                lead,
                self.last.map_or_else(Reading::default, Last::reading),
            )
        }
    }

    /// What the camera reads of her this frame.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    #[expect(
        clippy::struct_excessive_bools,
        reason = "the vector file's shape: skid, moonwalk, push, leap, held and rising are each \
                  an optional bool key of `samus`"
    )]
    struct SamusShape {
        position: [Ps; 2],
        facing: FacingName,
        #[serde(default)]
        skid: bool,
        #[serde(default)]
        moonwalk: bool,
        #[serde(default)]
        push: bool,
        #[serde(default)]
        leap: bool,
        #[serde(default)]
        held: bool,
        #[serde(default)]
        rising: bool,
        #[serde(default)]
        placed: Option<u16>,
    }

    impl SamusShape {
        fn samus(&self) -> Samus {
            let outputs = MotionOutputs {
                placed: self.placed.map(PlacementY),
                turns: TurnsRound {
                    skid: self.skid,
                    moonwalk: self.moonwalk,
                    push: self.push,
                },
                leap: self.leap,
                rising: self.rising,
            };
            Samus {
                position: pair(self.position),
                facing: self.facing.facing(),
                motion: if self.held {
                    Motion::Held
                } else {
                    Motion::Runs(outputs)
                },
            }
        }

        /// How the camera reads her on this frame when the vector gives no `after.last`, as
        /// the file's header states it: `before` on a held frame, the frame's own reads
        /// otherwise (spec `GoingBackwards`: out of the leap, any of the skid, the moonwalk
        /// and the push; in it, none of them).
        fn reading(&self, before: Reading) -> Reading {
            if self.held {
                return before;
            }
            let turned = self.skid || self.moonwalk || self.push;
            Reading {
                backwards: if self.leap { !turned } else { turned },
                rising: self.rising,
            }
        }
    }

    /// Which way she faces.
    #[derive(Deserialize, Clone, Copy)]
    enum FacingName {
        Left,
        Right,
        Screen,
    }

    impl FacingName {
        const fn facing(self) -> Facing {
            match self {
                Self::Left => Facing::Left,
                Self::Right => Facing::Right,
                Self::Screen => Facing::Screen,
            }
        }
    }

    /// A `PPPP.SSSS` quantity: four hex digits of pixel part, four of subpixel part.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(try_from = "String")]
    struct Ps(Fixed);

    impl TryFrom<String> for Ps {
        type Error = String;

        fn try_from(s: String) -> Result<Self, String> {
            let part = |p: &str| {
                (p.len() == 4 && p.chars().all(|c| c.is_ascii_hexdigit()))
                    .then(|| u16::from_str_radix(p, 16).ok())
                    .flatten()
            };
            s.split_once('.')
                .and_then(|(p, sub)| Some(fixed(num::Wrapping(part(p)?), part(sub)?)))
                .map(Self)
                .ok_or_else(|| format!("not a P.S quantity: {s}"))
        }
    }

    /// `[x, y]` as a pair.
    const fn pair([x, y]: [Ps; 2]) -> Pair<Fixed> {
        Pair { x: x.0, y: y.0 }
    }

    impl RoomShape {
        /// The room: its rows of screens, each as wide as the first, then the run below them
        /// continuing them.
        fn room(self) -> Room {
            let width = self.screens.first().map_or(0, |row| row.0.len());
            assert!(
                self.screens.iter().all(|row| row.0.len() == width),
                "rows of one width"
            );
            let size = Pair {
                x: width,
                y: self.screens.len(),
            };
            let below = self.below.map(|b| b.0).unwrap_or_default();
            let run = self.screens.into_iter().flat_map(|row| row.0).chain(below);
            let [while_not_rising, while_rising] = self.heights;
            let heights = Heights {
                while_not_rising: num::Wrapping(while_not_rising),
                while_rising: num::Wrapping(while_rising),
            };
            Room::new(run.collect(), size, heights).expect("a valid room")
        }
    }

    /// The file's vectors; a key or a name the shape doesn't know fails the read.
    fn vectors() -> VectorFile {
        toml::from_str::<VectorFile>(&vector_file::read("world-camera").unwrap())
            .unwrap_or_else(|e| panic!("the vector file doesn't read: {e}"))
    }

    fn show(p: Pair<Fixed>) -> String {
        let part = |v: Fixed| format!("{:04X}.{:04X}", v.pixel().0, v.sub());
        format!("[{}, {}]", part(p.x), part(p.y))
    }

    /// Runs one vector: its id, and `Err` naming what differs.
    fn run(v: Vector) -> (String, Result<(), String>) {
        let Vector {
            id,
            source,
            entries: _,
            room,
            lead,
            lead_set,
            time_stopped,
            before,
            samus,
            after,
            rules,
        } = v;
        assert!(
            matches!(source, Source::Constructed),
            "full frames are constructed"
        );
        let room = room.room();
        let frame = Frame {
            samus: samus.samus(),
            room: &room,
            lead: LeadChanges {
                room_built: false,
                boss_sets: lead_set.map(Lead::setting),
            },
            time_stopped,
        };
        let before = before.camera(lead.setting());
        let got = before.step(&rules.rules(), &frame);
        // Following doesn't change the lead; a boss's lead holds from this frame.
        let lead_after = lead_set.unwrap_or(lead).setting();
        let last_after = after
            .last
            .map_or_else(|| samus.reading(before.last_read()), Last::reading);
        let mut wrong = Vec::new();
        if got.lead() != lead_after {
            wrong.push(format!(
                "lead: expected {lead_after:?}, got {:?}",
                got.lead()
            ));
        }
        if got.last_read() != last_after {
            wrong.push(format!(
                "last: expected {last_after:?}, got {:?}",
                got.last_read()
            ));
        }
        let after = after.camera(lead_after);
        if got.position() != after.position() {
            wrong.push(format!(
                "camera: expected {}, got {}",
                show(after.position()),
                show(got.position())
            ));
        }
        if got.seen() != after.seen() {
            wrong.push(format!(
                "seen: expected {}, got {}",
                show(after.seen()),
                show(got.seen())
            ));
        }
        if got.vertical_fraction() != after.vertical_fraction() {
            wrong.push(format!(
                "vertical_fraction: expected {:?}, got {:?}",
                after.vertical_fraction(),
                got.vertical_fraction()
            ));
        }
        let result = if wrong.is_empty() {
            Ok(())
        } else {
            Err(wrong.join("; "))
        };
        (id, result)
    }

    /// Receipt-only cases use an ordinary camera follow with irrelevant open room content;
    /// they assert no movement of a passage or another domain that the spec leaves out.
    fn run_distance(v: DistanceVector) -> (String, Result<(), String>) {
        match v.source {
            Source::Recorded => {
                assert!(
                    v.row.is_some() && v.frame.is_some(),
                    "recorded observation identified"
                );
            }
            Source::Constructed => {
                assert!(v.row.is_none() && v.frame.is_none(), "constructed receipt");
            }
        }
        let zero = fixed(num::Wrapping(0), 0);
        let view = ViewPosition(Pair { x: zero, y: zero });
        let remembered = RememberedPosition(Pair {
            x: zero,
            y: v.seen_y.map_or(zero, |p| p.0),
        });
        let camera = Camera::restore(
            view,
            remembered,
            VerticalFraction(v.before),
            LeadSetting::Ahead,
            Reading::default(),
        );
        let got = match v.operation {
            Operation::Follow => {
                let room = Room::new(
                    vec![ScreenKind::Open],
                    Pair { x: 1, y: 1 },
                    Heights {
                        while_not_rising: num::Wrapping(0),
                        while_rising: num::Wrapping(0),
                    },
                )
                .unwrap();
                assert!(v.seen_y.is_some(), "following needs remembered y");
                camera.step(
                    &Rules::REFERENCE,
                    &Frame {
                        samus: Samus {
                            position: Pair {
                                x: zero,
                                y: v.samus_y.unwrap().0,
                            },
                            facing: Facing::Right,
                            motion: Motion::Runs(MotionOutputs {
                                placed: v.placed.map(PlacementY),
                                turns: TurnsRound {
                                    skid: false,
                                    moonwalk: false,
                                    push: false,
                                },
                                leap: false,
                                rising: false,
                            }),
                        },
                        room: &room,
                        lead: LeadChanges::NONE,
                        time_stopped: false,
                    },
                )
            }
            Operation::Retain => camera.with_view(view).with_remembered(remembered),
            Operation::Initialize => Camera::initialise(view, remembered),
        };
        let actual = got.vertical_fraction().0;
        let result = if actual == v.after {
            Ok(())
        } else {
            Err(format!(
                "vertical_fraction: expected {}, got {actual}",
                v.after
            ))
        };
        (v.id, result)
    }

    /// Lead cases: the lead setting after one frame's changes, from a camera holding `before`.
    fn run_lead(v: LeadVector) -> (String, Result<(), String>) {
        assert!(
            matches!(v.source, Source::Constructed),
            "lead cases are constructed"
        );
        let zero = fixed(num::Wrapping(0), 0);
        let origin = Pair { x: zero, y: zero };
        let camera = Camera::restore(
            ViewPosition(origin),
            RememberedPosition(origin),
            VerticalFraction::ZERO,
            v.before.setting(),
            Reading::default(),
        );
        let got = camera
            .change_lead(LeadChanges {
                room_built: v.room_built,
                boss_sets: v.lead_set.map(Lead::setting),
            })
            .lead();
        let expected = v.after.setting();
        let result = if got == expected {
            Ok(())
        } else {
            Err(format!("lead: expected {expected:?}, got {got:?}"))
        };
        (v.id, result)
    }

    #[test]
    fn every_vector_passes() {
        let file = vectors();
        let results: Vec<_> = file
            .vector
            .into_iter()
            .map(run)
            .chain(file.distance_vector.into_iter().map(run_distance))
            .chain(file.lead_vector.into_iter().map(run_lead))
            .collect();
        assert!(!results.is_empty(), "the file holds vectors");
        let failures: Vec<String> = results
            .iter()
            .filter_map(|(id, r)| r.as_ref().err().map(|e| format!("{id}: {e}")))
            .collect();
        assert!(
            failures.is_empty(),
            "{} of {} vectors fail:\n{}",
            failures.len(),
            results.len(),
            failures.join("\n")
        );
    }

    #[test]
    fn every_entry_checked_by_vectors_has_one() {
        // A name no catalogue entry has fails the read (`Entry`).
        let file = vectors();
        let named: Vec<String> = file
            .vector
            .into_iter()
            .flat_map(|v| v.entries)
            .chain(file.distance_vector.into_iter().flat_map(|v| v.entries))
            .chain(file.lead_vector.into_iter().flat_map(|v| v.entries))
            .map(|entry| entry.0)
            .collect();
        for b in &CATALOGUE {
            let id = format!("{:?}", b.id);
            let has = named.contains(&id);
            match b.checked {
                Checked::ByVectors => assert!(has, "{id} is checked by vectors but has none"),
                Checked::OriginalOnly => assert!(!has, "{id} is checked on the original only"),
            }
        }
    }

    /// A vector the shape reads, to change one key or name of at a time.
    const ONE: &str = r#"
[[vector]]
id = "one"
source = "constructed"
entries = ["Settling"]
room = { screens = ["O"], heights = [104, 150] }
before = { camera = ["0000.0000", "0000.0000"], seen = ["0000.0000", "0000.0000"] }
samus = { position = ["0000.0000", "0000.0000"], facing = "Right" }
after = { camera = ["0000.0000", "0000.0000"], seen = ["0000.0000", "0000.0000"] }
"#;

    #[test]
    fn a_key_or_a_name_the_shape_doesnt_know_fails_the_read() {
        let reads = |text: &str| toml::from_str::<VectorFile>(text).is_ok();
        assert!(reads(ONE), "the vector reads as it stands");
        let changes = [
            // A key no table gives, in each table of the file.
            ("[[vector]]", "extra = 1\n[[vector]]"),
            ("id = \"one\"", "id = \"one\"\nextra = 1"),
            ("heights = [104, 150]", "heights = [104, 150], extra = 1"),
            ("before = { camera", "before = { extra = 1, camera"),
            ("facing = \"Right\"", "facing = \"Right\", extra = 1"),
            ("after = { camera", "after = { extra = 1, camera"),
            // A name of each kind the shape doesn't know.
            ("\"constructed\"", "\"unknown\""),
            ("[\"Settling\"]", "[\"Unknown\"]"),
            ("[\"O\"]", "[\"X\"]"),
            ("\"Right\"", "\"Up\""),
            ("facing = \"Right\"", "facing = \"Right\", backwards = true"),
            ("facing = \"Right\"", "facing = \"Right\", skid = \"yes\""),
            (
                "after = { camera",
                "after = { last = { backwards = true }, camera",
            ),
            ("source", "lead_set = \"Far\"\nsource"),
            ("source", "lead = \"Far\"\nsource"),
            ("\"0000.0000\"", "\"0.0\""),
            (
                "source",
                "rules = { extra = \"0001.0000\", unknown = 1 }\nsource",
            ),
            ("source", "rules = { extra = \"0.0\" }\nsource"),
            ("facing = \"Right\"", "facing = \"Right\", placed = 65536"),
            (
                "facing = \"Right\"",
                "facing = \"Right\", placed = \"0001.8000\"",
            ),
        ];
        for (from, to) in changes {
            assert!(!reads(&ONE.replacen(from, to, 1)), "{to} reads");
        }
    }

    #[test]
    fn a_room_is_built_only_from_a_run_that_holds_it() {
        use types::ScreenKind::Open;
        let heights = Heights {
            while_not_rising: num::Wrapping(112),
            while_rising: num::Wrapping(160),
        };
        let build =
            |run: Vec<ScreenKind>, x: usize, y: usize| Room::new(run, Pair { x, y }, heights).err();
        assert_eq!(build(vec![Open], 0, 1), Some(RoomError::NoScreens));
        assert_eq!(build(vec![Open], 1, 0), Some(RoomError::NoScreens));
        assert_eq!(build(vec![Open; 3], 2, 2), Some(RoomError::MissingScreens));
        assert_eq!(build(vec![Open; 257], 257, 1), Some(RoomError::TooLarge));
        assert_eq!(build(vec![Open; 257], 1, 257), Some(RoomError::TooLarge));
        assert_eq!(build(vec![Open; 257], 256, 1), None);
    }
}
