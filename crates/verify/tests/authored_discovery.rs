use game::production::played::discovery::{CutEnd, Discovery, DiscoveryRequest, Frame, RoomView};
use types::Pair;
use verify::replay::{
    discovery::{HatchObservation, replay_hatch},
    result::Outcome,
};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Hatch {
    clip: scenes::discovery::scene::PictureShow,
    last: u64,
    expected: Vec<HatchObservation>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Hatches {
    shell: scenes::discovery::scene::SpriteRef,
    hatch_sound: sound::EffectOffer,
    cry_sound: sound::EffectOffer,
    baby: scenes::discovery::scene::PictureShow,
    quick: Hatch,
    slow: Hatch,
}

impl Hatches {
    fn scene(
        &self,
        hatch: scenes::discovery::scene::PictureShow,
    ) -> Result<Discovery, &'static str> {
        use data::assets::discovery::Scene;
        use data::spritemap::{Spritemap, SpritemapEntry};
        use scenes::discovery::scene::{DiscoveryScene, FragmentContent, ShellPictures, Track};
        use scenes::discovery::state::{Coord, MOST_FRAGMENTS, Offset};
        use types::program::{Program, Step};

        let fragment = FragmentContent {
            sprite: self.shell,
            anchor: Pair {
                x: Coord(0),
                y: Coord(0),
            },
            drift: Offset(0),
            track: Track::new(::std::vec::Vec::from([Offset(1)])).ok_or("fragment track")?,
        };
        Discovery::new(Scene {
            art: Vec::from([Spritemap {
                entries: Vec::from([SpritemapEntry::default()]),
            }]),
            scene: DiscoveryScene {
                home: Pair {
                    x: Coord(0),
                    y: Coord(0),
                },
                shell: ShellPictures {
                    closed: self.shell,
                    hatch,
                    spent: self.shell,
                    scatter_at: 0,
                    release_at: 0,
                },
                baby: self.baby.clone(),
                fragments: Vec::from_iter(std::iter::repeat_n(fragment, MOST_FRAGMENTS)),
                droplets: Vec::new(),
                splash: Program(Vec::from([Step::End])),
                hatch_sound: self.hatch_sound,
                cry_sound: self.cry_sound,
            },
        })
    }
}

const fn frame(cut: u64) -> Frame {
    Frame {
        cut: CutEnd::Finished,
        request: if cut == 1 {
            Some(DiscoveryRequest::StartDiscovery)
        } else {
            None
        },
        room: RoomView {
            centre: Pair {
                x: if cut == 1 { 200 } else { 100 },
                y: 0,
            },
            scroll: Pair { x: 0, y: 0 },
        },
    }
}

fn scenes() -> Result<Hatches, toml::de::Error> {
    const FIXTURE_HATCH_TEXT: &str = include_str!("../../../scenarios/replay/fixture_hatch.toml");
    toml::from_str(FIXTURE_HATCH_TEXT)
}

#[test]
fn authored_hatches_share_production_admission_and_replay() {
    let scenes = scenes().unwrap();
    for (hatch, last) in [(&scenes.quick, 3), (&scenes.slow, 4)] {
        assert_eq!(hatch.last, last);
        let inputs: Vec<Frame> = (1..=last).map(frame).collect();
        let run = |sequence, expected: &[HatchObservation]| {
            replay_hatch(
                scenes.scene(hatch.clip.clone()).unwrap(),
                last,
                sequence,
                expected,
            )
        };
        let counts = run(inputs.clone(), &hatch.expected).unwrap();
        let count = usize::try_from(last).unwrap();
        assert_eq!(counts.cuts, count);
        assert_eq!(counts.fields, count);
        assert_eq!(counts.outputs, count);
        assert_eq!(counts.restorations, count);

        let check_error = |sequence, expected: &[HatchObservation], cut, source: &str| {
            assert_eq!(
                run(sequence, expected),
                Err(Outcome::DataFailure {
                    cut: Some(cut),
                    source: source.into()
                }),
            );
        };
        let surplus = last + 1;
        let surplus_inputs: Vec<Frame> = inputs
            .iter()
            .copied()
            .chain(std::iter::once(frame(surplus)))
            .collect();
        let surplus_expected: Vec<HatchObservation> = hatch
            .expected
            .iter()
            .copied()
            .chain(std::iter::once(hatch.expected.last().copied().unwrap()))
            .collect();
        check_error(
            surplus_inputs.clone(),
            &hatch.expected,
            surplus,
            "surplus authored hatch input",
        );
        check_error(
            inputs.clone(),
            &surplus_expected,
            surplus,
            "surplus authored hatch observation",
        );
        check_error(
            inputs
                .get(..count - 1)
                .expect("the inputs before the last cut")
                .to_vec(),
            &surplus_expected,
            last,
            "cut outside recorded tape",
        );
        check_error(
            surplus_inputs,
            hatch
                .expected
                .get(..count - 1)
                .expect("the observations before the last cut"),
            last,
            "cut outside recorded tape",
        );
    }
}

#[test]
fn the_program_cannot_shorten_or_rewrite_the_expected_window() {
    let scenes = scenes().unwrap();
    let quick = &scenes.quick;
    let (ending, earlier) = quick.expected.split_last().unwrap();
    let wrong_reply: Vec<HatchObservation> = earlier
        .iter()
        .copied()
        .chain(std::iter::once(HatchObservation {
            reply: scenes::discovery::DiscoveryReply::Playing,
            egg: ending.egg,
        }))
        .collect();
    assert_eq!(
        replay_hatch(
            scenes.scene(quick.clip.clone()).unwrap(),
            quick.last,
            (1..=quick.last).map(frame).collect(),
            &wrong_reply,
        ),
        Err(Outcome::Difference {
            cut: 3,
            field: "discovery.page-three".into()
        }),
    );
    let run = |last, clip| {
        replay_hatch(
            scenes.scene(clip).unwrap(),
            last,
            (1..=quick.last).map(frame).collect(),
            &quick.expected,
        )
    };
    assert_eq!(
        run(quick.last, scenes.slow.clip.clone()),
        Err(Outcome::Difference {
            cut: 3,
            field: "discovery.egg".into()
        }),
    );
    assert_eq!(
        run(0, quick.clip.clone()),
        Err(Outcome::DataFailure {
            cut: None,
            source: "empty comparison schedule".into()
        })
    );
    assert_eq!(
        run(u64::MAX, quick.clip.clone()),
        Err(Outcome::DataFailure {
            cut: Some(4),
            source: "cut outside recorded tape".into()
        })
    );
}

#[test]
fn an_unresolved_hatch_drawing_is_refused_at_admission() {
    let scenes = scenes().unwrap();
    let mut hatch = scenes.quick.clip.clone();
    let Some(types::program::Step::Show { shows, .. }) = hatch.steps_mut().first_mut() else {
        panic!("quick hatch starts with a picture");
    };
    shows.drawing = scenes::discovery::scene::DrawingRef(1);
    assert_eq!(scenes.scene(hatch), Err("discovery picture"));
}
