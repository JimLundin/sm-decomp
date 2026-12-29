use super::AppearanceVectors;
use sound::CueId;
use std::collections::{BTreeMap, BTreeSet};

use player::appearance::{
    Ahead, Appearance, AppearanceContent, AppearanceRules, AppearanceUpdate, ArtDisplacement,
    BodyContent, BodyDrawing, BodyLook, BodyObject, Clip, Figure, FrameOutputs, FrameTiles,
    MissingLook, MountedFrame, ObjectSize, ObjectStyle, Step, StepPicture, TilesId, update,
};
use serde::Deserialize;
use types::Pair;

use super::{
    After, AheadTable, Before, ClipTable, Library, PartName, VectorContent, VectorInputs,
    after_state, asked, before_state, clip, frame, frame_parts, inputs, kept, read_file, untouched,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Art {
    body: String,
    tiles: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MountedArt {
    step: Step,
    art: Art,
}

#[derive(Deserialize)]
#[serde(try_from = "ArtRows")]
struct ClipArt {
    by_step: BTreeMap<Step, Art>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtRows {
    rows: vector_file::NonEmpty<MountedArt>,
}

impl TryFrom<ArtRows> for ClipArt {
    type Error = &'static str;
    fn try_from(rows: ArtRows) -> Result<Self, Self::Error> {
        let mut art = BTreeMap::new();
        if rows
            .rows
            .into_iter()
            .any(|row| art.insert(row.step, row.art).is_some())
        {
            Err("duplicate art for a clip step")
        } else {
            Ok(Self { by_step: art })
        }
    }
}
type ArtTable = BTreeMap<String, ClipArt>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    parts: Vec<PartName>,
    inputs: VectorInputs,
    ahead: AheadTable,
    after: After,
    sounds: Vec<CueId>,
    base: Art,
    look: Art,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProgramLookVector {
    id: String,
    source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    initial_base: Art,
    initial_look: Art,
    #[serde(default)]
    clips: BTreeMap<String, ClipTable>,
    base: ArtTable,
    replacement: ArtTable,
    cut: vector_file::NonEmpty<Cut>,
}

struct Labels<'a>(Vec<&'a str>);

impl<'a> Labels<'a> {
    fn from_art(art: impl Iterator<Item = &'a Art>) -> Self {
        let distinct = art
            .flat_map(|drawing| [drawing.body.as_str(), drawing.tiles.as_str()])
            .collect::<BTreeSet<&str>>();
        Self(distinct.into_iter().collect())
    }

    fn index(&self, name: &str) -> u16 {
        let index = self
            .0
            .iter()
            .position(|&label| label == name)
            .expect("expected a mounted art name");
        u16::try_from(index).expect("expected a fixture art name to fit a tile ID")
    }

    fn name(&self, index: u16) -> &str {
        self.0[usize::from(index)]
    }

    fn frame(&self, art: &Art) -> MountedFrame {
        MountedFrame {
            picture: Some(StepPicture {
                displacement: ArtDisplacement(0),
                upper: Some(Vec::from([BodyObject {
                    position: Pair { x: 0, y: 0 },
                    style: ObjectStyle {
                        tile: self.index(&art.body),
                        palette: 0,
                        size: ObjectSize::Small,
                        priority: 0,
                        flip: types::Flip::None,
                    },
                }])),
                chest: None,
                lower: None,
            }),
            tiles: Some(FrameTiles {
                top: TilesId(self.index(&art.tiles)),
                bottom: None,
            }),
        }
    }
}

fn by_step(rows: &ClipArt, labels: &Labels<'_>) -> impl Iterator<Item = (Step, MountedFrame)> {
    rows.by_step
        .iter()
        .map(|(&step, art)| (step, labels.frame(art)))
}

impl BodyContent for VectorContent<'_> {
    fn mounted_frame(&self, look: &BodyLook) -> Option<&MountedFrame> {
        self.clip(&look.figure)?.frame(look.step)
    }

    fn half_height(&self, _: &Figure) -> Option<u16> {
        None
    }
}

struct MountedClip {
    figure: Figure,
    original: Clip,
    replacement: Clip,
}

impl MountedClip {
    fn new(figure: Figure, [original, replacement]: [Clip; 2]) -> Self {
        Self {
            figure,
            original,
            replacement,
        }
    }
}

struct MountedLooks<'a> {
    base: VectorContent<'a>,
    alternate: VectorContent<'a>,
    labels: Labels<'a>,
}

#[derive(Debug, PartialEq, Eq)]
struct ObservedCut {
    after: Appearance,
    outputs: FrameOutputs,
}

struct PlayedCut<'a> {
    input: &'a Cut,
    observed: ObservedCut,
}

struct SavedCut<'a> {
    state: Appearance,
    figure: Figure,
    art: [&'a Art; 2],
}

impl ProgramLookVector {
    fn figures(&self) -> BTreeMap<&str, Figure> {
        let mut figures = BTreeMap::new();
        for (name, figure) in self.cut.iter().flat_map(Cut::selected_clips) {
            let previous = figures.insert(name, figure).unwrap_or(figure);
            assert_eq!(
                previous, figure,
                "{}: expected one figure per clip name",
                self.id
            );
            assert_eq!(
                figures
                    .iter()
                    .find(|&(&given, &seen)| given != name && seen == figure),
                None,
                "{}: expected one clip name per figure",
                self.id
            );
        }
        figures
    }

    fn run(&self, tables: &BTreeMap<String, ClipTable>, library: &Library) -> usize {
        let figures = self.figures();
        assert_eq!(
            self.base
                .keys()
                .chain(self.replacement.keys())
                .chain(self.clips.keys())
                .find(|name| !figures.contains_key(name.as_str())),
            None,
            "{}: expected every clip and frame table to name a figure",
            self.id
        );
        let labels = Labels::from_art(
            self.base
                .values()
                .chain(self.replacement.values())
                .flat_map(|rows| rows.by_step.values()),
        );
        let mounted_clips: Vec<MountedClip> = figures
            .into_iter()
            .map(|(name, figure)| MountedClip::new(figure, self.mount(name, tables, &labels)))
            .collect();
        let looks = MountedLooks {
            base: VectorContent {
                clips: mounted_clips
                    .iter()
                    .map(|clip| super::clip_for(clip.figure, &clip.original))
                    .collect(),
                library,
            },
            alternate: VectorContent {
                clips: mounted_clips
                    .iter()
                    .map(|clip| super::clip_for(clip.figure, &clip.replacement))
                    .collect(),
                library,
            },
            labels,
        };
        self.check_histories(&looks)
    }

    fn mount(
        &self,
        name: &str,
        tables: &BTreeMap<String, ClipTable>,
        labels: &Labels,
    ) -> [Clip; 2] {
        let table = self
            .clips
            .get(name)
            .or_else(|| tables.get(name))
            .expect("expected a defined clip");
        let mounted = self
            .base
            .get(name)
            .into_iter()
            .flat_map(|rows| by_step(rows, labels));
        let original = clip(table, mounted);
        let mut adjusted = original.clone();
        replace(&mut adjusted, self.replacement.get(name), labels, name);
        assert_same_playback(&original, &adjusted);
        [original, adjusted]
    }

    fn check_histories(&self, looks: &MountedLooks<'_>) -> usize {
        let initial = SavedCut {
            state: before_state(&self.before, untouched()),
            figure: inputs(&self.cut.first().inputs).figure,
            art: [&self.initial_base, &self.initial_look],
        };
        looks.check_art(initial.figure, initial.state, initial.art);
        let uninterrupted = self.played(initial.state, looks);
        let saved_cuts = uninterrupted.iter().map(|cut| SavedCut {
            state: cut.observed.after,
            figure: inputs(&cut.input.inputs).figure_after,
            art: cut.input.art(),
        });
        let cuts = std::iter::once(initial).chain(saved_cuts);
        for (
            resume,
            SavedCut {
                state: save,
                figure,
                art,
            },
        ) in cuts.enumerate()
        {
            let resumed = self.resumed(resume, save);
            looks.check_art(figure, resumed, art);
            let tail = uninterrupted
                .get(resume..)
                .expect("cut is inside the history");
            self.resume(resumed, looks, tail);
        }
        self.cut.len()
    }

    fn played(&self, initial: Appearance, looks: &MountedLooks<'_>) -> Vec<PlayedCut<'_>> {
        let mut uninterrupted: Vec<PlayedCut<'_>> = Vec::new();
        for input in &self.cut {
            let state = match uninterrupted.last() {
                None => initial,
                Some(cut) => cut.observed.after,
            };
            let observed = input.play(state, looks, &self.id);
            uninterrupted.push(PlayedCut { input, observed });
        }
        uninterrupted
    }

    fn resumed(&self, resume: usize, save: Appearance) -> Appearance {
        let resumed = kept(save);
        assert_eq!(
            resumed, save,
            "{} ({}): state at cut {resume}",
            self.id, self.source
        );
        assert_eq!(
            resumed.animation.progress.step(),
            save.animation.progress.step()
        );
        assert_eq!(
            resumed.animation.progress.time_left(),
            save.animation.progress.time_left()
        );
        resumed
    }

    fn resume(&self, mut state: Appearance, looks: &MountedLooks<'_>, tail: &[PlayedCut<'_>]) {
        for PlayedCut {
            input,
            observed: expected,
        } in tail
        {
            let observed = input.play(state, looks, &self.id);
            assert_eq!(&observed, expected, "{}: resumed history", self.id);
            state = observed.after;
        }
    }
}

fn assert_same_playback(base: &Clip, replacement: &Clip) {
    use types::program;

    assert_eq!(base.marks, replacement.marks);
    let playback = |clip: &Clip| {
        Vec::from_iter(clip.program().steps().iter().map(|step| match step {
            &program::Step::Show { hold, .. } => {
                player::appearance::AppearanceProgram::show(hold, None)
            }
            program::Step::Family(_)
            | program::Step::Goto(_)
            | program::Step::Repeat { .. }
            | program::Step::Signal(_)
            | program::Step::Spawn(_)
            | program::Step::End => step.clone(),
        }))
    };
    assert_eq!(playback(base), playback(replacement));
}

fn replace(clip: &mut Clip, rows: Option<&ClipArt>, labels: &Labels<'_>, name: &str) {
    if let Some(available) = rows {
        for (step, frame) in by_step(available, labels) {
            assert_ne!(
                clip.replace_frame(step, frame),
                None,
                "expected a base frame at {name} {step:?}"
            );
        }
    }
}

impl Cut {
    fn selected_clips(&self) -> [(&str, Figure); 2] {
        let given = inputs(&self.inputs);
        let first = self
            .inputs
            .clip
            .as_deref()
            .expect("expected the starting figure's clip");
        let next = self.inputs.clip_after.as_deref().unwrap_or(first);
        [(first, given.figure), (next, given.figure_after)]
    }

    fn art(&self) -> [&Art; 2] {
        [&self.base, &self.look]
    }

    fn play(&self, state: Appearance, looks: &MountedLooks<'_>, id: &str) -> ObservedCut {
        let frame = frame(&self.inputs, frame_parts(&self.parts, id));
        let expected_ahead = Ahead {
            end: self.ahead.end,
            spin_turn: self.ahead.turned_far,
        };
        let before = state.animation.progress;
        for content in [&looks.base, &looks.alternate] {
            assert_eq!(
                Ahead::of(&state, frame.inputs.figure, content),
                Ok(expected_ahead)
            );
            assert_eq!(
                Ahead::of(&state, frame.inputs.figure, content),
                Ok(expected_ahead)
            );
        }
        assert_eq!(
            state.animation.progress, before,
            "{id}: read-ahead kept progress"
        );
        let play = |content| {
            update(
                state,
                (
                    &frame,
                    player::appearance::BoostSound::Observed(sound::SoundsWaiting::NONE),
                ),
                content,
                &AppearanceRules::VANILLA,
            )
            .expect("expected the clip to play")
        };
        let observed = play(&looks.base);
        assert_eq!(play(&looks.alternate), observed);
        let AppearanceUpdate {
            appearance: after,
            outputs,
        } = observed;
        assert_eq!(after, after_state(&self.after, state));
        assert_eq!(asked(&outputs), self.sounds);
        looks.check_art(frame.inputs.figure_after, after, self.art());
        ObservedCut { after, outputs }
    }
}

impl MountedLooks<'_> {
    fn check_art(&self, figure: Figure, state: Appearance, expected: [&Art; 2]) {
        let look = BodyLook {
            figure,
            step: state.animation.progress.step(),
        };
        let at = super::body_vectors::point([0, 0]);
        let drawing = BodyDrawing {
            look,
            centre: at,
            layer_origin: at,
            rotating: None,
        };
        let [base, alternate] = expected;
        for (content, expected_art) in [(&self.base, base), (&self.alternate, alternate)] {
            let body = self.body_name(&drawing, content);
            let tiles = self.tiles_name(look, content);
            assert_eq!(
                body, expected_art.body,
                "body at {look:?}, {:?}",
                state.animation.progress
            );
            assert_eq!(
                tiles, expected_art.tiles,
                "tiles at {look:?}, {:?}",
                state.animation.progress
            );
        }
    }
    fn body_name(&self, drawing: &BodyDrawing, content: &VectorContent<'_>) -> &str {
        match drawing.picture(content) {
            Ok(draws) => {
                let [draw] = draws.as_array::<1>().expect("expected one draw");
                let [piece] = draw.pieces.as_array::<1>().expect("expected one piece");
                self.labels.name(piece.style.tile)
            }
            Err(MissingLook(missing)) => {
                assert_eq!(missing, drawing.look);
                "MissingLook"
            }
        }
    }

    fn tiles_name(&self, look: BodyLook, content: &VectorContent<'_>) -> &str {
        let Some(tiles) = look.frame(content).and_then(|frame| frame.tiles) else {
            return "SamusTiles";
        };
        assert_eq!(tiles.bottom, None);
        self.labels.name(tiles.top.0)
    }
}

#[test]
fn body_and_tile_looks_follow_uninterrupted_and_restored_progress() {
    let AppearanceVectors { file, library } = read_file();
    let cuts: usize = file
        .program_look
        .iter()
        .map(|vector| vector.run(&file.clips, &library))
        .sum();
    assert_eq!(cuts.max(file.program_look.len()), cuts);
}

#[test]
fn saved_progress_rejects_out_of_range_and_unrelated_cursor_state() {
    use player::appearance::{ClipProgress, Frames};
    use types::program::{self, At, Cursor, StepIndex, Times};

    #[derive(serde::Serialize)]
    struct RawAnimation {
        progress: Cursor,
        stage: player::appearance::BoostStage,
        laps_left: player::appearance::LapsLeft,
    }

    for (step, left) in [
        (Step::FIRST, Frames::NONE),
        (Step::SECOND, Frames::LAST),
        (Step(u8::MAX), Frames(u8::MAX)),
    ] {
        let progress = ClipProgress::new(step, left);
        let state = Appearance {
            animation: untouched().animation.with_progress(progress),
            ..untouched()
        };
        let resumed = kept(state);
        assert_eq!(resumed.animation.progress.step(), step);
        assert_eq!(resumed.animation.progress.time_left(), left);
        assert_eq!(ClipProgress::try_from(Cursor::from(progress)), Ok(progress));
    }

    let on = Cursor::from(ClipProgress::new(Step::FIRST, Frames::LAST));
    let impossible = [
        Cursor {
            at: At::On(StepIndex(256)),
            ..on
        },
        Cursor {
            at: At::Before(StepIndex(256)),
            ..on
        },
        Cursor {
            hold: program::Frames::of::<256>(),
            ..on
        },
        Cursor {
            counter: Times::new(1),
            ..on
        },
        Cursor {
            at: At::Before(StepIndex(0)),
            hold: program::Frames::of::<2>(),
            ..on
        },
    ];
    for cursor in impossible {
        assert_ne!(ClipProgress::try_from(cursor).err(), None, "{cursor:?}");
        let before = untouched().animation;
        let raw = RawAnimation {
            progress: cursor,
            stage: before.stage,
            laps_left: before.laps_left,
        };
        let saved = toml::to_string(&raw).expect("expected a save with a raw cursor");
        assert_ne!(
            toml::from_str::<player::appearance::Animation>(&saved).err(),
            None,
            "{cursor:?}"
        );
    }
}

fn terminal_clip(terminal: Step) -> Clip {
    use player::appearance::{AppearanceProgram, ClipMarks, Control};
    use types::program::{self, Program};

    let picture = StepPicture {
        displacement: ArtDisplacement(0),
        upper: None,
        chest: None,
        lower: None,
    };
    let mounted = MountedFrame {
        picture: None,
        tiles: Some(FrameTiles {
            top: TilesId(32),
            bottom: Some(TilesId(33)),
        }),
    };
    let replacement = MountedFrame {
        picture: Some(picture),
        tiles: None,
    };
    let show = AppearanceProgram::show(super::hold(1), None);
    let end = program::Step::Family(Control::End);
    let rows = std::iter::repeat_n(show, usize::from(u8::MAX))
        .chain([end])
        .collect();
    let mut clip = Clip::new(Program(rows), ClipMarks::default());
    assert_eq!(clip.mount_frame(terminal, mounted.clone()), Ok(()));
    assert_eq!(clip.replace_frame(Step::FIRST, replacement.clone()), None);
    assert_eq!(
        clip.replace_frame(terminal, replacement.clone()),
        Some(mounted.clone())
    );
    assert_eq!(clip.frame(terminal), Some(&replacement));
    assert_eq!(clip.frame(Step::FIRST), None);
    assert_ne!(clip.replace_frame(terminal, mounted), None);
    clip
}

#[test]
fn the_last_supported_position_counts_down_and_keeps_its_exact_due_time() {
    use player::appearance::{ClipProgress, FramePart, Frames};

    let AppearanceVectors { library, .. } = read_file();
    let terminal = Step(u8::MAX);
    let clip = terminal_clip(terminal);

    let given = VectorInputs {
        pose: super::upright(player::pose::Action::Falling),
        ..VectorInputs::default()
    };
    let frame = frame(&given, types::set_of([FramePart::Movement]));
    let figure = frame.inputs.figure;
    let content = VectorContent {
        clips: Vec::from([super::clip_for(figure, &clip)]),
        library: &library,
    };
    let look = BodyLook {
        figure,
        step: terminal,
    };
    assert_eq!(
        look.frame(&content)
            .and_then(|shown| shown.tiles)
            .and_then(|tiles| tiles.bottom),
        Some(TilesId(33))
    );
    let point = super::body_vectors::point([0, 0]);
    let drawing = BodyDrawing {
        look,
        centre: point,
        layer_origin: point,
        rotating: None,
    };
    assert_eq!(drawing.picture(&content), Err(MissingLook(look)));

    let play = |state| {
        update(
            state,
            (
                &frame,
                player::appearance::BoostSound::Observed(sound::SoundsWaiting::NONE),
            ),
            &content,
            &AppearanceRules::VANILLA,
        )
        .unwrap()
    };
    for (left, next) in [(0, 0), (1, 1), (2, 1), (255, 254)] {
        let before = untouched();
        let state = Appearance {
            animation: before
                .animation
                .with_progress(ClipProgress::new(terminal, Frames(left))),
            ..before
        };
        let ahead = Ahead {
            end: None,
            spin_turn: player::appearance::SpinTurn::NotFarEnough,
        };
        assert_eq!(Ahead::of(&state, figure, &content), Ok(ahead));
        let observed = play(state);
        assert_eq!(play(kept(state)), observed);
        let AppearanceUpdate {
            appearance: after,
            outputs,
        } = observed;
        assert_eq!(
            after.animation.progress,
            ClipProgress::new(terminal, Frames(next))
        );
        assert_eq!(outputs.offers().collect::<Vec<_>>(), []);
    }
}

#[test]
fn replacing_a_show_leaves_an_identical_neighbour_at_its_own_step() {
    use player::appearance::{
        AppearanceProgram, ClipMarks, ClipProgress, Control, FramePart, Frames,
    };
    use types::program::Program;

    let AppearanceVectors { library, .. } = read_file();
    let base_art = Art {
        body: "base body".to_owned(),
        tiles: "base tiles".to_owned(),
    };
    let new_art = Art {
        body: "new body".to_owned(),
        tiles: "new tiles".to_owned(),
    };
    let labels = Labels::from_art([&base_art, &new_art].into_iter());
    let base_frame = labels.frame(&base_art);
    let new_frame = labels.frame(&new_art);
    let program = Program(Vec::from([
        AppearanceProgram::show(super::hold(2), Some(base_frame.clone())),
        AppearanceProgram::show(super::hold(3), None),
        types::program::Step::Family(Control::Again(Step::FIRST)),
    ]));
    let marks = ClipMarks {
        contacts: std::iter::once(Step::SECOND).collect(),
        ..ClipMarks::default()
    };
    let mut base = Clip::new(program, marks);
    assert_eq!(base.mount_frame(Step::SECOND, base_frame.clone()), Ok(()));
    assert_eq!(base.mount_frame(Step(3), base_frame.clone()), Err(Step(3)));
    assert_eq!(base.frame(Step::FIRST), base.frame(Step::SECOND));
    let mut alternate = base.clone();
    assert_eq!(
        alternate.replace_frame(Step::FIRST, new_frame.clone()),
        Some(base_frame)
    );
    assert_eq!(alternate.frame(Step::FIRST), Some(&new_frame));
    assert_eq!(alternate.at(Step::SECOND), base.at(Step::SECOND));
    assert_same_playback(&base, &alternate);

    let given = VectorInputs {
        pose: super::upright(player::pose::Action::Running),
        ..VectorInputs::default()
    };
    let frame = frame(&given, types::set_of([FramePart::Movement]));
    let figure = frame.inputs.figure;
    let looks = MountedLooks {
        base: VectorContent {
            clips: Vec::from([super::clip_for(figure, &base)]),
            library: &library,
        },
        alternate: VectorContent {
            clips: Vec::from([super::clip_for(figure, &alternate)]),
            library: &library,
        },
        labels,
    };
    let start = untouched();
    let animation = start.animation;
    let mut state = kept(Appearance {
        animation: player::appearance::Animation {
            progress: ClipProgress::new(Step::FIRST, Frames(2)),
            ..animation
        },
        ..start
    });
    looks.check_art(figure, state, [&base_art, &new_art]);
    for (step, left, replacement, sound) in [
        (Step::FIRST, 1, &new_art, None),
        (Step::SECOND, 3, &base_art, None),
        (Step::SECOND, 2, &base_art, None),
        (Step::SECOND, 1, &base_art, None),
        (Step::FIRST, 2, &new_art, Some(CueId::Footstep)),
    ] {
        let read_ahead = |look| Ahead::of(&state, figure, look).unwrap();
        assert_eq!(read_ahead(&looks.base), read_ahead(&looks.alternate));
        let play = |look| {
            update(
                state,
                (
                    &frame,
                    player::appearance::BoostSound::Observed(sound::SoundsWaiting::NONE),
                ),
                look,
                &AppearanceRules::VANILLA,
            )
            .unwrap()
        };
        let observed = play(&looks.base);
        assert_eq!(play(&looks.alternate), observed);
        let after = observed.appearance;
        let outputs = observed.outputs;
        assert_eq!(
            after.animation.progress,
            ClipProgress::new(step, Frames(left))
        );
        assert_eq!(
            outputs.offers().collect::<Vec<_>>(),
            sound.map(sound::EffectOffer::usual).as_slice()
        );
        looks.check_art(figure, after, [&base_art, replacement]);
        state = after;
    }
}
