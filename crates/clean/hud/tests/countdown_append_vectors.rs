#![cfg(test)]

use enum_map::EnumMap;
use hud::{
    CountdownArt, CountdownContribution, CountdownPicture, CountdownRefusal, Digit, Figure, Flip,
    Pair, PicturePlace, TimeLeft,
};
use render::budget::{Placement, Rules, SlotsUsed};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteColourRow, SpriteFigure, SpriteLook, SpritePicture, SpritePiece, SpritePriority,
    SpriteRequestOutcome, SpriteSize,
};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde::de::IntoDeserializer;

const RULES: Rules = Rules::REFERENCE;
const MIDDLE: [u16; 2] = [128, 128];
const TIME_PICTURE: u16 = 10;
const INVENTED_OWN_ROW: u8 = 2;
const TIME: &str = "TIME";

#[test]
fn the_ten_digits_are_the_countdown_indices() {
    use enum_map::Enum;

    for index in 0..10 {
        let digit = Digit::new(index).unwrap();
        assert_eq!(Digit::from_usize(usize::from(index)), digit);
        assert_eq!(digit.into_usize(), usize::from(index));
    }
    assert!(Digit::new(10).is_none());
    assert_eq!(Digit::from_usize(10).value(), 0);
}

#[derive(Deserialize)]
struct AppendFile {
    countdown_append: Vec<CountdownVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CountdownVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    picture: Option<PictureKind>,
    start: Option<u16>,
    place: Option<[u16; 2]>,
    time: Option<[u8; 3]>,
    figures: Option<Vec<String>>,
    columns: Option<Vec<u16>>,
    written_columns: Option<Vec<u16>>,
    written_slots: Option<Vec<u16>>,
    written_colours: Option<Vec<u8>>,
    unshown: Option<u16>,
    next: Option<u16>,
    counts: Option<[usize; 11]>,
    refusal: Option<RefusalIn>,
    prepared_before: Option<String>,
    prepared: Option<String>,
    cuts: Option<Vec<CutIn>>,
    input_piece: Option<InputPieceIn>,
    normalized_offset: Option<PieceOffset>,
    output_piece: Option<OutputPieceIn>,
    #[serde(rename = "publishes")]
    _publication_is_the_adapters: Option<Publication>,
    #[serde(rename = "displayed_before")]
    _displayed_before_is_the_adapters: Option<IgnoredAny>,
    #[serde(rename = "displayed")]
    _displayed_is_the_adapters: Option<IgnoredAny>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum PictureKind {
    Kept,
    Absent,
    Shown,
}

#[derive(Deserialize, Clone, Copy, Debug)]
enum RefusalIn {
    Art,
    Aggregate,
}

#[derive(Deserialize)]
enum Publication {
    Held,
    Publishes,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutIn {
    picture: PictureKind,
    prepared: String,
    #[serde(rename = "publishes")]
    _publication_is_the_adapters: Publication,
    #[serde(rename = "displayed")]
    _displayed_is_the_adapters: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputPieceIn {
    #[serde(rename = "x")]
    _x_is_the_adapters: IgnoredAny,
    #[serde(rename = "y")]
    _y_is_the_adapters: IgnoredAny,
    #[serde(rename = "picture")]
    _picture_is_the_adapters: IgnoredAny,
    #[serde(rename = "priority")]
    _priority_is_the_adapters: IgnoredAny,
    colour: SpriteColourRow,
    size: String,
    flip: Flip,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputPieceIn {
    column: u16,
    row: u8,
    picture: SpritePicture,
    colour: SpriteColourRow,
    priority: SpritePriority,
    size: String,
    flip: Flip,
}

fn size(name: &str) -> SpriteSize {
    let lower = name.to_lowercase();
    let deserializer: serde::de::value::StrDeserializer<'_, serde::de::value::Error> =
        lower.as_str().into_deserializer();
    SpriteSize::deserialize(deserializer).unwrap()
}

fn figure(name: &str) -> Figure {
    if name == TIME {
        return Figure::Time;
    }
    Figure::Digit(Digit::new(name.parse().unwrap()).unwrap())
}

fn identity(figure: Figure) -> SpritePicture {
    let number = match figure {
        Figure::Time => TIME_PICTURE,
        Figure::Digit(digit) => u16::from(digit.value()),
    };
    SpritePicture::new(number).unwrap()
}

fn plain_piece(picture: SpritePicture) -> SpritePiece {
    SpritePiece {
        offset: PieceOffset::new(0, 0).unwrap(),
        look: SpriteLook {
            size: SpriteSize::Small,
            picture,
            colour_row: SpriteColourRow::new(INVENTED_OWN_ROW).unwrap(),
            priority: SpritePriority::BEHIND_ALL,
            flip: Flip::None,
        },
    }
}

#[derive(Debug)]
struct TooManyPiecesInContent;

enum Content {
    OnePieceEach,
    Counts([usize; 11]),
    TimeOnly(SpritePiece),
}

impl Content {
    fn of(vector: &CountdownVector) -> Self {
        match (
            vector.counts,
            &vector.normalized_offset,
            &vector.input_piece,
        ) {
            (Some(counts), _, _) => Self::Counts(counts),
            (None, Some(offset), Some(input)) => Self::TimeOnly(normalised(*offset, input, vector)),
            (None, _, _) => Self::OnePieceEach,
        }
    }

    fn resolve(&self) -> Result<CountdownArt, TooManyPiecesInContent> {
        let figure = |figure: Figure, count: usize| {
            SpriteFigure::new(vec![plain_piece(identity(figure)); count], Vec::new())
                .ok_or(TooManyPiecesInContent)
        };
        match self {
            Self::OnePieceEach => Ok(CountdownArt {
                time: figure(Figure::Time, 1)?,
                digits: EnumMap::from_fn(|digit| figure(Figure::Digit(digit), 1).unwrap()),
            }),
            Self::Counts([time, digits @ ..]) => counted_art(*time, digits, figure),
            Self::TimeOnly(piece) => Ok(CountdownArt {
                time: SpriteFigure::new(vec![*piece], Vec::new()).unwrap(),
                digits: EnumMap::from_fn(|_| SpriteFigure::EMPTY),
            }),
        }
    }
}

fn normalised(offset: PieceOffset, input: &InputPieceIn, vector: &CountdownVector) -> SpritePiece {
    let output = vector.output_piece.as_ref().unwrap();
    SpritePiece {
        offset,
        look: SpriteLook {
            size: size(&input.size),
            picture: output.picture,
            colour_row: input.colour,
            priority: output.priority,
            flip: input.flip,
        },
    }
}

fn picture_of(kind: PictureKind, vector: &CountdownVector) -> CountdownPicture {
    let [x, y] = vector.place.unwrap_or(MIDDLE);
    let [minutes, seconds, hundredths] = vector.time.unwrap_or_default();
    match kind {
        PictureKind::Kept => CountdownPicture::Kept,
        PictureKind::Absent => CountdownPicture::Absent,
        PictureKind::Shown => CountdownPicture::Shown {
            place: PicturePlace::new(Pair { x, y }).unwrap(),
            time: TimeLeft::new(minutes, seconds, hundredths).unwrap(),
        },
    }
}

type Answer = Result<CountdownContribution, CountdownRefusal<TooManyPiecesInContent>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtRead {
    Read,
    Unread,
}

struct Run {
    answer: Answer,
    art: ArtRead,
}

fn counted_art(
    time: usize,
    digits: &[usize; 10],
    figure: impl Fn(Figure, usize) -> Result<SpriteFigure, TooManyPiecesInContent>,
) -> Result<CountdownArt, TooManyPiecesInContent> {
    let mut resolved = Vec::new();
    for (value, &count) in (0..).zip(digits) {
        resolved.push(figure(Figure::Digit(Digit::new(value).unwrap()), count)?);
    }
    Ok(CountdownArt {
        time: figure(Figure::Time, time)?,
        digits: EnumMap::from_array(resolved.try_into().unwrap()),
    })
}

fn run(picture: CountdownPicture, content: &Content, from: SlotsUsed) -> Run {
    let mut art = ArtRead::Unread;
    let answer = picture.sprite_contribution(
        || {
            art = ArtRead::Read;
            content.resolve()
        },
        RULES,
        from,
    );
    Run { answer, art }
}

fn prepared_after(before: &str, answer: &Answer) -> Option<String> {
    match answer {
        Ok(CountdownContribution::Kept) | Err(_) => Some(before.to_owned()),
        Ok(CountdownContribution::Absent) => Some(String::new()),
        Ok(CountdownContribution::Placed(_)) => None,
    }
}

fn check_reads(kind: PictureKind, run: &Run, problems: &mut Vec<String>) {
    let expected = match kind {
        PictureKind::Kept => ArtRead::Unread,
        PictureKind::Absent | PictureKind::Shown => ArtRead::Read,
    };
    same(
        &format!("{kind:?}'s art"),
        Some(expected),
        &run.art,
        problems,
    );
}

fn check_answer(vector: &CountdownVector, run: &Run, problems: &mut Vec<String>) {
    match (&run.answer, vector.refusal) {
        (Err(CountdownRefusal::Art(_)), Some(RefusalIn::Art))
        | (Err(CountdownRefusal::TooManyPieces), Some(RefusalIn::Aggregate))
        | (Ok(_), None) => (),
        (other, expected) => problems.push(format!("expected refusal {expected:?}, got {other:?}")),
    }
    let start = vector.start.unwrap_or(0);
    match &run.answer {
        Ok(CountdownContribution::Placed(placed)) => check_placed(vector, placed, problems),
        Ok(CountdownContribution::Kept | CountdownContribution::Absent) | Err(_) => {
            same(
                "written slots",
                vector.written_slots.as_deref(),
                &&[][..],
                problems,
            );
            same("next", vector.next, &start, problems);
        }
    }
}

fn check_placed(
    vector: &CountdownVector,
    placed: &render::sprite::SpriteContribution,
    problems: &mut Vec<String>,
) {
    let slots: Vec<u16> = placed
        .writes
        .iter()
        .map(|piece| match piece.placement {
            Placement::Slot(slot) => slot.get(),
            Placement::Beyond(setting) => RULES.slots.slots().strict_add(setting.get()),
        })
        .collect();
    let columns: Vec<u16> = placed
        .writes
        .iter()
        .map(|piece| piece.decoded.encoded_position().0)
        .collect();
    let colours: Vec<u8> = placed
        .writes
        .iter()
        .map(|p| p.look.colour_row.get())
        .collect();
    let unshown = placed
        .outcomes
        .iter()
        .map(|outcome| match outcome {
            SpriteRequestOutcome::Admitted { capped, .. } => capped.0,
            SpriteRequestOutcome::MissingLayer | SpriteRequestOutcome::OutsideWindow => {
                panic!("each countdown request is admitted")
            }
        })
        .sum::<u16>();
    same(
        "written slots",
        vector.written_slots.as_deref(),
        &slots.as_slice(),
        problems,
    );
    same(
        "written columns",
        vector.written_columns.as_deref(),
        &columns.as_slice(),
        problems,
    );
    same(
        "written colours",
        vector.written_colours.as_deref(),
        &colours.as_slice(),
        problems,
    );
    same("unshown", vector.unshown, &unshown, problems);
    same("next", vector.next, &placed.next.0, problems);
    if let Some(names) = &vector.figures {
        let expected: Vec<(usize, SpritePicture)> = names
            .iter()
            .map(|name| identity(figure(name)))
            .enumerate()
            .take(placed.writes.len())
            .collect();
        let written: Vec<(usize, SpritePicture)> = placed
            .writes
            .iter()
            .map(|piece| (piece.request.0, piece.look.picture))
            .collect();
        same(
            "written figures in layout order",
            Some(expected),
            &written,
            problems,
        );
    }
    if let Some(output) = &vector.output_piece {
        check_output(output, placed, problems);
    }
}

fn check_output(
    output: &OutputPieceIn,
    placed: &render::sprite::SpriteContribution,
    problems: &mut Vec<String>,
) {
    let Some(piece) = placed.writes.first() else {
        problems.push("the normalised piece was not written".into());
        return;
    };
    let look = piece.look;
    let (column, row) = piece.decoded.encoded_position();
    let got = (
        column,
        row,
        look.picture,
        look.colour_row,
        look.priority,
        look.size,
        look.flip,
    );
    let expected = (
        output.column,
        output.row,
        output.picture,
        output.colour,
        output.priority,
        size(&output.size),
        output.flip,
    );
    same("output piece", Some(expected), &got, problems);
}

fn check_layout(vector: &CountdownVector, content: &Content, problems: &mut Vec<String>) {
    let (Some(names), Some(columns)) = (&vector.figures, &vector.columns) else {
        return;
    };
    let pieces = content.resolve().unwrap().pieces();
    let picture = picture_of(PictureKind::Shown, vector);
    let laid = picture.layout(&pieces).unwrap();
    let figures: Vec<Figure> = laid.figures.iter().map(|placed| placed.figure).collect();
    let at: Vec<u16> = laid.figures.iter().map(|placed| placed.at.x).collect();
    let expected_figures: Vec<Figure> = names.iter().map(|name| figure(name)).collect();
    same("figures", Some(expected_figures), &figures, problems);
    same(
        "columns",
        Some(columns.as_slice()),
        &at.as_slice(),
        problems,
    );
}

fn same<T: PartialEq + core::fmt::Debug>(
    what: &str,
    expected: Option<T>,
    got: &T,
    problems: &mut Vec<String>,
) {
    if let Some(expected) = expected
        && expected != *got
    {
        problems.push(format!("{what}: expected {expected:?}, got {got:?}"));
    }
}

fn check_cuts(vector: &CountdownVector, content: &Content, problems: &mut Vec<String>) {
    let Some(cuts) = &vector.cuts else {
        return;
    };
    let mut prepared = vector.prepared_before.clone().unwrap_or_default();
    for cut in cuts {
        let run = run(picture_of(cut.picture, vector), content, SlotsUsed::NONE);
        check_reads(cut.picture, &run, problems);
        prepared = prepared_after(&prepared, &run.answer).unwrap_or_default();
        same(
            "prepared",
            Some(cut.prepared.as_str()),
            &prepared.as_str(),
            problems,
        );
    }
}

fn check(vector: &CountdownVector) -> Vec<String> {
    let mut problems = Vec::new();
    let content = Content::of(vector);
    check_layout(vector, &content, &mut problems);
    check_cuts(vector, &content, &mut problems);
    if vector.cuts.is_some() {
        return problems;
    }
    let kind = vector.picture.unwrap_or(PictureKind::Shown);
    let from = SlotsUsed(vector.start.unwrap_or(0));
    let run = run(picture_of(kind, vector), &content, from);
    check_reads(kind, &run, &mut problems);
    check_answer(vector, &run, &mut problems);
    if let (Some(before), Some(expected)) = (&vector.prepared_before, &vector.prepared) {
        let after = prepared_after(before, &run.answer);
        same(
            "prepared",
            Some(Some(expected.clone())),
            &after,
            &mut problems,
        );
    }
    problems
}

#[test]
fn every_countdown_append_vector_passes() {
    let file: AppendFile = toml::from_str(&vector_file::read("interface-hud").unwrap()).unwrap();
    assert!(!file.countdown_append.is_empty());
    let failures: Vec<String> = file
        .countdown_append
        .iter()
        .flat_map(|vector| {
            check(vector)
                .into_iter()
                .map(|problem| format!("{}: {problem}", vector.id))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
