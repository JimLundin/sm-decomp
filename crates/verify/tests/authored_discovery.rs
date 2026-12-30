#![cfg(test)]

use game::production::played::discovery::{
    CutEnd, Discovery, DiscoveryError, DiscoveryRequest, Frame, RoomView,
};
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
    fn fragment(&self) -> Option<scenes::discovery::scene::FragmentContent> {
        use scenes::discovery::scene::{FragmentContent, Track};
        use scenes::discovery::state::{Coord, Offset};
        Some(FragmentContent {
            sprite: self.shell,
            anchor: Pair {
                x: Coord(0),
                y: Coord(0),
            },
            drift: Offset(0),
            track: Track::new(::std::vec::Vec::from([Offset(1)]))?,
        })
    }

    fn scene(
        &self,
        hatch: scenes::discovery::scene::PictureShow,
    ) -> Result<Discovery, DiscoveryError> {
        use data::assets::discovery::Scene;
        use data::spritemap::{Spritemap, SpritemapEntry};
        use scenes::discovery::scene::{DiscoveryScene, ShellPictures};
        use scenes::discovery::state::{Coord, MOST_FRAGMENTS};
        use types::program::{Program, Step};

        let fragment = self.fragment().expect("fragment track");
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
        let counts = run_hatch(&scenes, hatch, inputs, &hatch.expected).unwrap();
        let count = usize::try_from(last).unwrap();
        assert_eq!(counts.cuts, count);
        assert_eq!(counts.fields, count);
        assert_eq!(counts.outputs, count);
        assert_eq!(counts.restorations, count);
        check_surplus(&scenes, hatch);
    }
}

fn run_hatch(
    scenes: &Hatches,
    hatch: &Hatch,
    sequence: Vec<Frame>,
    expected: &[HatchObservation],
) -> Result<verify::replay::result::Counts, Outcome> {
    replay_hatch(
        scenes.scene(hatch.clip.clone()).unwrap(),
        hatch.last,
        sequence,
        expected,
    )
}

struct Refused {
    sequence: Vec<Frame>,
    expected: Vec<HatchObservation>,
    cut: u64,
    source: String,
}

fn check_refused(scenes: &Hatches, hatch: &Hatch, refused: Refused) {
    assert_eq!(
        run_hatch(scenes, hatch, refused.sequence, &refused.expected),
        Err(Outcome::DataFailure {
            cut: Some(refused.cut),
            source: refused.source
        }),
    );
}

fn surplus_inputs(last: u64) -> Vec<Frame> {
    (1..=last)
        .chain(std::iter::once(last.strict_add(1)))
        .map(frame)
        .collect()
}

fn surplus_expected(hatch: &Hatch) -> Vec<HatchObservation> {
    hatch
        .expected
        .iter()
        .copied()
        .chain(std::iter::once(hatch.expected.last().copied().unwrap()))
        .collect()
}

fn check_surplus(scenes: &Hatches, hatch: &Hatch) {
    let last = hatch.last;
    check_refused(
        scenes,
        hatch,
        Refused {
            sequence: surplus_inputs(last),
            expected: hatch.expected.clone(),
            cut: last.strict_add(1),
            source: "surplus authored hatch input".into(),
        },
    );
    check_refused(
        scenes,
        hatch,
        Refused {
            sequence: (1..=last).map(frame).collect(),
            expected: surplus_expected(hatch),
            cut: last.strict_add(1),
            source: "surplus authored hatch observation".into(),
        },
    );
    check_truncated(scenes, hatch);
}

fn check_truncated(scenes: &Hatches, hatch: &Hatch) {
    let last = hatch.last;
    let inputs: Vec<Frame> = (1..=last).map(frame).collect();
    let count = usize::try_from(last).unwrap();
    check_refused(
        scenes,
        hatch,
        Refused {
            sequence: inputs
                .get(..count.strict_sub(1))
                .expect("the inputs before the last cut")
                .to_vec(),
            expected: surplus_expected(hatch),
            cut: last,
            source: "cut outside recorded tape".into(),
        },
    );
    check_refused(
        scenes,
        hatch,
        Refused {
            sequence: surplus_inputs(last),
            expected: hatch
                .expected
                .get(..count.strict_sub(1))
                .expect("the observations before the last cut")
                .to_vec(),
            cut: last,
            source: "cut outside recorded tape".into(),
        },
    );
}

fn wrong_reply(hatch: &Hatch) -> Vec<HatchObservation> {
    let (ending, earlier) = hatch.expected.split_last().unwrap();
    earlier
        .iter()
        .copied()
        .chain(std::iter::once(HatchObservation {
            reply: scenes::discovery::DiscoveryReply::Playing,
            egg: ending.egg,
        }))
        .collect()
}

#[test]
fn the_program_cannot_shorten_or_rewrite_the_expected_window() {
    let scenes = scenes().unwrap();
    let quick = &scenes.quick;
    let wrong_reply = wrong_reply(quick);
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
    check_window_edges(&scenes);
}

fn check_window_edges(scenes: &Hatches) {
    let quick = &scenes.quick;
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
    let shows = hatch
        .steps_mut()
        .first_mut()
        .and_then(|step| match step {
            types::program::Step::Show { shows, .. } => Some(shows),
            types::program::Step::Goto(_)
            | types::program::Step::Repeat { .. }
            | types::program::Step::Signal(_)
            | types::program::Step::Spawn(_)
            | types::program::Step::Family(_)
            | types::program::Step::End => None,
        })
        .expect("quick hatch starts with a picture");
    *shows = scenes::discovery::scene::SpriteRef {
        drawing: scenes::discovery::scene::DrawingRef(1),
        ..*shows
    };
    assert_eq!(
        scenes.scene(hatch),
        Err(DiscoveryError::Picture(
            data::assets::discovery::PictureError::Drawing
        ))
    );
}
