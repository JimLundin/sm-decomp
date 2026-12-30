use super::AppearanceVectors;
use core::cmp::Ordering;
use sound::CueId;
use std::collections::{BTreeMap, BTreeSet};

use player::appearance::{
    Ahead, Appearance, ArtDisplacement, BodyDrawing, BodyLook, BodyObject, Clip, Figure,
    FrameTiles, MissingLook, MountedFrame, Step, StepPicture, TilesId,
};
use render::SpriteSet;
use render::sprite::{SpriteLook, SpritePicture, SpritePriority, SpriteSize};
use serde::Deserialize;
use types::Pair;

use super::{
    After, AheadTable, AppearanceUpdate, Before, ClipTable, Library, PartName, StepFrame,
    VectorContent, VectorInputs, after_state, asked, before_state, clip, frame, frame_parts,
    inputs, kept, read_file, untouched,
};

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Art {
    body: String,
    tiles: String,
}

impl Art {
    fn named(name: &str) -> Self {
        Self {
            body: format!("{name} body"),
            tiles: format!("{name} tiles"),
        }
    }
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
    type Error = String;
    fn try_from(rows: ArtRows) -> Result<Self, Self::Error> {
        let by_step = rows.rows.into_iter().try_fold(BTreeMap::new(), with_art)?;
        Ok(Self { by_step })
    }
}

fn with_art(
    mut by_step: BTreeMap<Step, Art>,
    row: MountedArt,
) -> Result<BTreeMap<Step, Art>, String> {
    match by_step.insert(row.step, row.art) {
        Some(_) => Err(String::from("duplicate art for a clip step")),
        None => Ok(by_step),
    }
}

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
    pub(crate) entries: Vec<String>,
    before: Before,
    initial_base: Art,
    initial_look: Art,
    #[serde(default)]
    clips: BTreeMap<String, ClipTable>,
    base: BTreeMap<String, ClipArt>,
    replacement: BTreeMap<String, ClipArt>,
    cut: vector_file::NonEmpty<Cut>,
}

struct Labels(Vec<String>);

impl Labels {
    fn from_art(art: &[&Art]) -> Self {
        let distinct = art
            .iter()
            .flat_map(|drawing| [drawing.body.clone(), drawing.tiles.clone()])
            .collect::<BTreeSet<String>>();
        Self(distinct.into_iter().collect())
    }

    fn index(&self, name: &str) -> u16 {
        let index = self
            .0
            .iter()
            .position(|label| label == name)
            .expect("expected a mounted art name");
        u16::try_from(index).expect("expected a fixture art name to fit a tile ID")
    }

    fn name(&self, index: u16) -> &str {
        self.0
            .get(usize::from(index))
            .expect("expected a fixture art name")
    }

    fn frame(&self, art: &Art) -> MountedFrame {
        MountedFrame {
            picture: Some(StepPicture {
                displacement: ArtDisplacement(0),
                upper: Some(Vec::from([BodyObject {
                    position: Pair { x: 0, y: 0 },
                    style: SpriteLook {
                        picture: SpritePicture::new(self.index(&art.body)).unwrap(),
                        colour_row: SpriteSet::FIRST,
                        size: SpriteSize::Small,
                        priority: SpritePriority::BEHIND_ALL,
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

fn by_step(rows: &ClipArt, labels: &Labels) -> impl Iterator<Item = StepFrame> {
    rows.by_step.iter().map(|(&step, art)| StepFrame {
        step,
        frame: labels.frame(art),
    })
}

impl VectorContent {
    fn mounted_frame(&self, look: BodyLook) -> Option<&MountedFrame> {
        self.clips
            .iter()
            .find(|entry| entry.figure == look.figure)?
            .clip
            .frame(look.step)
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

struct MountedLooks {
    base: VectorContent,
    alternate: VectorContent,
    labels: Labels,
}

struct PlayedCut<'a> {
    input: &'a Cut,
    observed: AppearanceUpdate,
}

struct History {
    state: Appearance,
}

impl History {
    fn play<'cut>(&mut self, input: &'cut Cut, looks: &MountedLooks, id: &str) -> PlayedCut<'cut> {
        let observed = input.play(self.state, looks, id);
        self.state = observed.after;
        PlayedCut { input, observed }
    }
}

struct SavedCut {
    state: Appearance,
    figure: Figure,
    art: [Art; 2],
}

impl ProgramLookVector {
    fn figures(&self) -> BTreeMap<&str, Figure> {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let figures = self
            .cut
            .iter()
            .flat_map(Cut::selected_clips)
            .map(|clip| (clip.name, clip.figure))
            .collect::<BTreeMap<&str, Figure>>();
        for SelectedClip { name, figure } in self.cut.iter().flat_map(Cut::selected_clips) {
            assert_eq!(
                figures.get(name),
                Some(&figure),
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
        figures
    }

    fn run(&self, tables: &BTreeMap<String, ClipTable>, library: &Library) -> usize {
        let figures = self.figures();
        let labels = Labels::from_art(
            &self
                .base
                .values()
                .chain(self.replacement.values())
                .flat_map(|rows| rows.by_step.values())
                .collect::<Vec<&Art>>(),
        );
        let mounted_clips = figures
            .into_iter()
            .map(|(name, figure)| MountedClip::new(figure, self.mount(name, tables, &labels)))
            .collect::<Vec<MountedClip>>();
        let looks = MountedLooks {
            base: library.content(
                mounted_clips
                    .iter()
                    .map(|clip| super::clip_for(clip.figure, &clip.original))
                    .collect(),
            ),
            alternate: library.content(
                mounted_clips
                    .iter()
                    .map(|clip| super::clip_for(clip.figure, &clip.replacement))
                    .collect(),
            ),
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
            .flat_map(|rows| by_step(rows, labels))
            .collect::<Vec<StepFrame>>();
        let original = clip(table, mounted);
        let mut adjusted = original.clone();
        replace(&mut adjusted, self.replacement.get(name), labels, name);
        assert_same_playback(&original, &adjusted);
        [original, adjusted]
    }

    fn check_histories(&self, looks: &MountedLooks) -> usize {
        let initial = SavedCut {
            state: before_state(&self.before, untouched()),
            figure: inputs(&self.cut.first().inputs).figure,
            art: [self.initial_base.clone(), self.initial_look.clone()],
        };
        looks.check_art(initial.figure, initial.state, initial.art.each_ref());
        let uninterrupted: Vec<PlayedCut<'_>> = self
            .cut
            .iter()
            .scan(
                History {
                    state: initial.state,
                },
                |history, input| Some(history.play(input, looks, &self.id)),
            )
            .collect();
        let saved_cuts = uninterrupted.iter().map(|cut| SavedCut {
            state: cut.observed.after,
            figure: inputs(&cut.input.inputs).figure_after,
            art: cut.input.art().map(Art::clone),
        });
        let cuts = std::iter::once(initial).chain(saved_cuts);
        for (resume, SavedCut { state, figure, art }) in cuts.enumerate() {
            let resumed = self.restored(resume, state);
            looks.check_art(figure, resumed, art.each_ref());
            let tail = uninterrupted
                .get(resume..)
                .expect("cut is inside the history");
            self.resume(resumed, looks, tail);
        }
        self.cut.len()
    }

    fn restored(&self, resume: usize, save: Appearance) -> Appearance {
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

    fn resume(&self, state: Appearance, looks: &MountedLooks, tail: &[PlayedCut<'_>]) {
        let _ = tail
            .iter()
            .fold(state, |now, cut| self.replayed(now, looks, cut));
    }

    fn replayed(
        &self,
        state: Appearance,
        looks: &MountedLooks,
        PlayedCut {
            input,
            observed: expected,
        }: &PlayedCut<'_>,
    ) -> Appearance {
        let observed = input.play(state, looks, &self.id);
        assert_eq!(&observed, expected, "{}: resumed history", self.id);
        observed.after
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

fn replace(clip: &mut Clip, rows: Option<&ClipArt>, labels: &Labels, name: &str) {
    if let Some(available) = rows {
        for StepFrame { step, frame } in by_step(available, labels) {
            assert_ne!(
                clip.replace_frame(step, frame),
                None,
                "expected a base frame at {name} {step:?}"
            );
        }
    }
}

struct SelectedClip<'cut> {
    name: &'cut str,
    figure: Figure,
}

impl Cut {
    fn selected_clips(&self) -> [SelectedClip<'_>; 2] {
        let given = inputs(&self.inputs);
        let first = self
            .inputs
            .clip
            .as_deref()
            .expect("expected the starting figure's clip");
        let next = self.inputs.clip_after.as_deref().unwrap_or(first);
        [
            SelectedClip {
                name: first,
                figure: given.figure,
            },
            SelectedClip {
                name: next,
                figure: given.figure_after,
            },
        ]
    }

    fn art(&self) -> [&Art; 2] {
        [&self.base, &self.look]
    }

    fn play(&self, state: Appearance, looks: &MountedLooks, id: &str) -> AppearanceUpdate {
        let frame = frame(&self.inputs, frame_parts(&self.parts, id));
        let expected_ahead = Ahead {
            end: self.ahead.end,
            spin_turn: self
                .ahead
                .turned_far
                .unwrap_or(player::appearance::SpinTurn::NotFarEnough),
        };
        let before = state.animation.progress;
        for content in [&looks.base, &looks.alternate] {
            assert_eq!(
                Ahead::of(&state, frame.inputs.figure, &content.view()),
                Ok(expected_ahead)
            );
            assert_eq!(
                Ahead::of(&state, frame.inputs.figure, &content.view()),
                Ok(expected_ahead)
            );
        }
        assert_eq!(
            state.animation.progress, before,
            "{id}: read-ahead kept progress"
        );
        let observed =
            super::try_update(state, &frame, &looks.base).expect("expected the clip to play");
        assert_eq!(
            super::try_update(state, &frame, &looks.alternate).expect("expected the clip to play"),
            observed
        );
        assert_eq!(observed.after, after_state(&self.after, state));
        assert_eq!(asked(&observed.outputs), self.sounds);
        looks.check_art(frame.inputs.figure_after, observed.after, self.art());
        observed
    }
}

impl MountedLooks {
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
        for (content, expected_art) in [&self.base, &self.alternate].into_iter().zip(expected) {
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
    fn body_name(&self, drawing: &BodyDrawing, content: &VectorContent) -> &str {
        match drawing.picture(content.mounted_frame(drawing.look)) {
            Ok(draws) => {
                let [draw] = draws.as_array::<1>().expect("expected one draw");
                let [piece] = draw.pieces.as_array::<1>().expect("expected one piece");
                self.labels.name(piece.style.picture.get())
            }
            Err(MissingLook(missing)) => {
                assert_eq!(missing, drawing.look);
                "MissingLook"
            }
        }
    }

    fn tiles_name(&self, look: BodyLook, content: &VectorContent) -> &str {
        let Some(tiles) = content.mounted_frame(look).and_then(|frame| frame.tiles) else {
            return "SamusTiles";
        };
        assert_eq!(tiles.bottom, None);
        let TilesId(top) = tiles.top;
        self.labels.name(top)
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
    assert_ne!(cuts.cmp(&file.program_look.len()), Ordering::Less);
}

#[derive(serde::Serialize)]
struct RawAnimation {
    progress: types::program::Cursor,
    stage: player::appearance::BoostStage,
    laps_left: player::appearance::LapsLeft,
}

#[test]
fn saved_progress_in_range_restores() {
    use player::appearance::{ClipProgress, Frames};
    use types::program::Cursor;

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
}

fn impossible_cursors() -> [types::program::Cursor; 5] {
    use player::appearance::{ClipProgress, Frames};
    use types::program::{self, At, Cursor, StepIndex, Times};

    let on = Cursor::from(ClipProgress::new(Step::FIRST, Frames::LAST));
    [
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
    ]
}

#[test]
fn saved_progress_rejects_out_of_range_and_unrelated_cursor_state() {
    use player::appearance::ClipProgress;

    for cursor in impossible_cursors() {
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

fn untouched_at(progress: player::appearance::ClipProgress) -> Appearance {
    let before = untouched();
    Appearance {
        animation: before.animation.with_progress(progress),
        ..before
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
    let rows = std::iter::repeat_n(
        AppearanceProgram::show(super::hold(1), None),
        usize::from(u8::MAX),
    )
    .chain([program::Step::Family(Control::End)]);
    let mut clip = Clip::new(Program(rows.collect()), ClipMarks::default());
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

fn check_terminal_look(figure: Figure, terminal: Step, content: &VectorContent) {
    let look = BodyLook {
        figure,
        step: terminal,
    };
    assert_eq!(
        content
            .mounted_frame(look)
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
    assert_eq!(
        drawing.picture(content.mounted_frame(look)),
        Err(MissingLook(look))
    );
}

#[test]
fn the_last_supported_position_counts_down_and_keeps_its_exact_due_time() {
    use player::appearance::{ClipProgress, Frames};

    let AppearanceVectors { library, .. } = read_file();
    let terminal = Step(u8::MAX);
    let clip = terminal_clip(terminal);
    let frame = frame_for(player::pose::Action::Falling);
    let figure = frame.inputs.figure;
    let content = library.content(Vec::from([super::clip_for(figure, &clip)]));
    check_terminal_look(figure, terminal, &content);
    for (left, next) in [(0, 0), (1, 1), (2, 1), (255, 254)] {
        let state = untouched_at(ClipProgress::new(terminal, Frames(left)));
        let ahead = Ahead {
            end: None,
            spin_turn: player::appearance::SpinTurn::NotFarEnough,
        };
        assert_eq!(Ahead::of(&state, figure, &content.view()), Ok(ahead));
        let observed = super::try_update(state, &frame, &content).unwrap();
        assert_eq!(
            super::try_update(kept(state), &frame, &content).unwrap(),
            observed
        );
        assert_played(&observed, ClipProgress::new(terminal, Frames(next)), None);
    }
}

fn neighbour_clips(base_frame: &MountedFrame, new_frame: &MountedFrame) -> [Clip; 2] {
    use player::appearance::{AppearanceProgram, ClipMarks, Control};
    use types::program::Program;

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
        Some(base_frame.clone())
    );
    assert_eq!(alternate.frame(Step::FIRST), Some(new_frame));
    assert_eq!(alternate.at(Step::SECOND), base.at(Step::SECOND));
    assert_same_playback(&base, &alternate);
    [base, alternate]
}

fn assert_played(
    observed: &AppearanceUpdate,
    progress: player::appearance::ClipProgress,
    sound: Option<CueId>,
) {
    assert_eq!(observed.after.animation.progress, progress);
    assert_eq!(
        observed.outputs.offers().collect::<Vec<_>>(),
        sound.map(sound::EffectOffer::usual).as_slice()
    );
}

fn observe_both(
    state: Appearance,
    frame: &player::appearance::AppearanceFrame,
    looks: &MountedLooks,
) -> AppearanceUpdate {
    let figure = frame.inputs.figure;
    let read_ahead = |look: &VectorContent| Ahead::of(&state, figure, &look.view()).unwrap();
    assert_eq!(read_ahead(&looks.base), read_ahead(&looks.alternate));
    let observed = super::try_update(state, frame, &looks.base).unwrap();
    assert_eq!(
        super::try_update(state, frame, &looks.alternate).unwrap(),
        observed
    );
    observed
}

fn frame_for(action: player::pose::Action) -> player::appearance::AppearanceFrame {
    let given = VectorInputs {
        pose: super::StartingFigure {
            figure: super::upright(action),
        },
        ..VectorInputs::default()
    };
    frame(
        &given,
        types::set_of([player::appearance::FramePart::Movement]),
    )
}

#[test]
fn replacing_a_show_leaves_an_identical_neighbour_at_its_own_step() {
    use player::appearance::{ClipProgress, Frames};

    let AppearanceVectors { library, .. } = read_file();
    let base_art = Art::named("base");
    let new_art = Art::named("new");
    let labels = Labels::from_art(&[&base_art, &new_art]);
    let [base, alternate] = neighbour_clips(&labels.frame(&base_art), &labels.frame(&new_art));
    let frame = frame_for(player::pose::Action::Running);
    let figure = frame.inputs.figure;
    let looks = MountedLooks {
        base: library.content(Vec::from([super::clip_for(figure, &base)])),
        alternate: library.content(Vec::from([super::clip_for(figure, &alternate)])),
        labels,
    };
    let start = kept(untouched_at(ClipProgress::new(Step::FIRST, Frames(2))));
    looks.check_art(figure, start, [&base_art, &new_art]);
    let _ = [
        PlayedLook::new(Step::FIRST, 1, [&base_art, &new_art], None),
        PlayedLook::new(Step::SECOND, 3, [&base_art, &base_art], None),
        PlayedLook::new(Step::SECOND, 2, [&base_art, &base_art], None),
        PlayedLook::new(Step::SECOND, 1, [&base_art, &base_art], None),
        PlayedLook::new(Step::FIRST, 2, [&base_art, &new_art], Some(CueId::Footstep)),
    ]
    .into_iter()
    .fold(start, |state, played| played.check(state, &frame, &looks));
}

struct PlayedLook {
    progress: player::appearance::ClipProgress,
    art: [Art; 2],
    sound: Option<CueId>,
}

impl PlayedLook {
    fn new(step: Step, left: u8, art: [&Art; 2], sound: Option<CueId>) -> Self {
        Self {
            progress: player::appearance::ClipProgress::new(step, player::appearance::Frames(left)),
            art: art.map(Art::clone),
            sound,
        }
    }

    fn check(
        &self,
        state: Appearance,
        frame: &player::appearance::AppearanceFrame,
        looks: &MountedLooks,
    ) -> Appearance {
        let observed = observe_both(state, frame, looks);
        assert_played(&observed, self.progress, self.sound);
        looks.check_art(frame.inputs.figure, observed.after, self.art.each_ref());
        observed.after
    }
}
