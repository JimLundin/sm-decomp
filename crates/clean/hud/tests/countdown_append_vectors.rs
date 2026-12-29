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
use vector_file::NonEmpty;

const RULES: Rules = Rules::REFERENCE;
const MIDDLE: [u16; 2] = [128, 128];
const TIME_PICTURE: u16 = 10;
const INVENTED_OWN_ROW: u8 = 2;

#[test]
fn the_ten_digits_are_the_countdown_indices() {
    use enum_map::Enum;

    for index in 0..10 {
        let digit = Digit::new(index).unwrap();
        assert_eq!(Digit::from_usize(usize::from(index)), digit);
        assert_eq!(digit.into_usize(), usize::from(index));
    }
    assert_eq!(Digit::new(10), None);
    assert_eq!(Digit::from_usize(10).value(), 0);
}

#[derive(Deserialize)]
struct AppendFile {
    countdown_append: NonEmpty<CountdownVector>,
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
    layout: Option<[Column; hud::FIGURES]>,
    writes: Option<Vec<Write>>,
    unshown: Option<u16>,
    next: Option<u16>,
    counts: Option<[usize; 11]>,
    refusal: Option<RefusalIn>,
    prepared_before: Option<String>,
    prepared: Option<String>,
    cuts: Option<NonEmpty<CutIn>>,
    input_piece: Option<InputPieceIn>,
    normalized_offset: Option<PieceOffset>,
    output_piece: Option<OutputPieceIn>,
    #[serde(rename = "publishes")]
    _adapter_publication: Option<Publication>,
    #[serde(rename = "displayed_before")]
    _adapter_displayed_before: Option<IgnoredAny>,
    #[serde(rename = "displayed")]
    _adapter_displayed: Option<IgnoredAny>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum PictureKind {
    Kept,
    Absent,
    Shown,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum RefusalIn {
    Art,
    Aggregate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AnswerKind {
    Accepted,
    Refused(RefusalIn),
    OverBudget,
}

fn answer_kind(
    answer: &Result<CountdownContribution, CountdownRefusal<ContentOverflow>>,
) -> AnswerKind {
    match answer {
        Ok(_) => AnswerKind::Accepted,
        Err(CountdownRefusal::Art(_)) => AnswerKind::Refused(RefusalIn::Art),
        Err(CountdownRefusal::TooManyPieces) => AnswerKind::Refused(RefusalIn::Aggregate),
        Err(CountdownRefusal::Budget(_)) => AnswerKind::OverBudget,
    }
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
    _adapter_publication: Publication,
    #[serde(rename = "displayed")]
    _adapter_displayed: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputPieceIn {
    #[serde(rename = "x")]
    _adapter_x: IgnoredAny,
    #[serde(rename = "y")]
    _adapter_y: IgnoredAny,
    #[serde(rename = "picture")]
    _adapter_picture: IgnoredAny,
    #[serde(rename = "priority")]
    _adapter_priority: IgnoredAny,
    colour: SpriteColourRow,
    size: SpriteSize,
    flip: Flip,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct OutputPieceIn {
    column: u16,
    row: u8,
    picture: SpritePicture,
    colour: SpriteColourRow,
    priority: SpritePriority,
    size: SpriteSize,
    flip: Flip,
}

impl core::fmt::Debug for OutputPieceIn {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter
            .debug_tuple("")
            .field(&self.column)
            .field(&self.row)
            .field(&self.picture)
            .field(&self.colour)
            .field(&self.priority)
            .field(&self.size)
            .field(&self.flip)
            .finish()
    }
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Column {
    figure: Figure,
    column: u16,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Write {
    slot: u16,
    column: u16,
    colour: SpriteColourRow,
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
struct ContentOverflow;

enum Content {
    OnePieceEach,
    Counts {
        time: usize,
        digits: EnumMap<Digit, usize>,
    },
    TimeOnly(SpritePiece),
}

impl Content {
    fn of(vector: &CountdownVector) -> Self {
        match (
            vector.counts,
            &vector.normalized_offset,
            &vector.input_piece,
        ) {
            (Some([time, digits @ ..]), _, _) => Self::Counts {
                time,
                digits: EnumMap::from_array(digits),
            },
            (None, &Some(offset), Some(input)) => Self::TimeOnly(normalised(offset, input, vector)),
            (None, _, _) => Self::OnePieceEach,
        }
    }

    fn resolve(&self) -> Result<CountdownArt, ContentOverflow> {
        match self {
            Self::OnePieceEach => Ok(CountdownArt {
                time: figure_art(Figure::Time, 1)?,
                digits: EnumMap::from_fn(one_piece_digit),
            }),
            &Self::Counts { time, digits } => Ok(CountdownArt {
                time: figure_art(Figure::Time, time)?,
                digits: digits.try_map(digit_art)?,
            }),
            &Self::TimeOnly(piece) => Ok(CountdownArt {
                time: SpriteFigure::new(Vec::from([piece]), Vec::new()).unwrap(),
                digits: EnumMap::from_fn(no_digit_art),
            }),
        }
    }
}

fn figure_art(figure: Figure, count: usize) -> Result<SpriteFigure, ContentOverflow> {
    SpriteFigure::new(
        Vec::from_iter(std::iter::repeat_n(plain_piece(identity(figure)), count)),
        Vec::new(),
    )
    .ok_or(ContentOverflow)
}

fn digit_art(digit: Digit, count: usize) -> Result<SpriteFigure, ContentOverflow> {
    figure_art(Figure::Digit(digit), count)
}

fn one_piece_digit(digit: Digit) -> SpriteFigure {
    digit_art(digit, 1).unwrap()
}

const fn no_digit_art(_: Digit) -> SpriteFigure {
    SpriteFigure::EMPTY
}

fn normalised(offset: PieceOffset, input: &InputPieceIn, vector: &CountdownVector) -> SpritePiece {
    let output = vector.output_piece.as_ref().unwrap();
    SpritePiece {
        offset,
        look: SpriteLook {
            size: input.size,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtRead {
    Read,
    Unread,
}

struct Run {
    answer: Result<CountdownContribution, CountdownRefusal<ContentOverflow>>,
    art: ArtRead,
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

fn prepared_after(
    before: &str,
    answer: &Result<CountdownContribution, CountdownRefusal<ContentOverflow>>,
) -> Option<String> {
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
    let expected = match vector.refusal {
        None => AnswerKind::Accepted,
        Some(refusal) => AnswerKind::Refused(refusal),
    };
    if answer_kind(&run.answer) != expected {
        problems.push(format!(
            "expected refusal {:?}, got {:?}",
            vector.refusal, run.answer
        ));
    }
    let start = vector.start.unwrap_or(0);
    match &run.answer {
        Ok(CountdownContribution::Placed(placed)) => check_placed(vector, placed, problems),
        Ok(CountdownContribution::Kept | CountdownContribution::Absent) | Err(_) => {
            same(
                "written pieces",
                vector.writes.as_deref(),
                &[].as_slice(),
                problems,
            );
            same("next", vector.next, &start, problems);
        }
    }
}

#[derive(Debug, PartialEq)]
struct RequestPicture {
    request: render::sprite::SpriteRequestIndex,
    picture: SpritePicture,
}

const fn admitted_cap(outcome: &SpriteRequestOutcome) -> Option<u16> {
    match outcome {
        SpriteRequestOutcome::Admitted { capped, .. } => Some(capped.0),
        SpriteRequestOutcome::MissingLayer | SpriteRequestOutcome::OutsideWindow => None,
    }
}

fn placed_writes(placed: &render::sprite::SpriteContribution) -> Vec<Write> {
    placed
        .writes
        .iter()
        .map(|piece| Write {
            slot: match piece.placement {
                Placement::Slot(slot) => slot.get(),
                Placement::Beyond(setting) => RULES.slots.slots().strict_add(setting.get()),
            },
            column: piece.decoded.encoded_position().0,
            colour: piece.look.colour_row,
        })
        .collect()
}

fn check_layout_order(
    names: &[Column; hud::FIGURES],
    placed: &render::sprite::SpriteContribution,
    problems: &mut Vec<String>,
) {
    let expected: Vec<RequestPicture> = names
        .iter()
        .enumerate()
        .map(|(request, expected)| RequestPicture {
            request: render::sprite::SpriteRequestIndex(request),
            picture: identity(expected.figure),
        })
        .take(placed.writes.len())
        .collect();
    let written: Vec<RequestPicture> = placed
        .writes
        .iter()
        .map(|piece| RequestPicture {
            request: piece.request,
            picture: piece.look.picture,
        })
        .collect();
    same(
        "written figures in layout order",
        Some(expected),
        &written,
        problems,
    );
}

fn check_placed(
    vector: &CountdownVector,
    placed: &render::sprite::SpriteContribution,
    problems: &mut Vec<String>,
) {
    let writes = placed_writes(placed);
    let unshown = placed
        .outcomes
        .iter()
        .map(admitted_cap)
        .sum::<Option<u16>>()
        .expect("each countdown request is admitted");
    same(
        "written pieces",
        vector.writes.as_deref(),
        &writes.as_slice(),
        problems,
    );
    same("unshown", vector.unshown, &unshown, problems);
    same("next", vector.next, &placed.next.0, problems);
    if let Some(names) = &vector.layout {
        check_layout_order(names, placed, problems);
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
    match placed.writes.first() {
        None => problems.push("the normalised piece was not written".into()),
        Some(piece) => {
            let look = piece.look;
            let (column, row) = piece.decoded.encoded_position();
            let got = &OutputPieceIn {
                column,
                row,
                picture: look.picture,
                colour: look.colour_row,
                priority: look.priority,
                size: look.size,
                flip: look.flip,
            };
            same("output piece", Some(output), &got, problems);
        }
    }
}

fn check_layout(vector: &CountdownVector, content: &Content, problems: &mut Vec<String>) {
    if let Some(expected) = vector.layout {
        let pieces = content.resolve().unwrap().pieces();
        let picture = picture_of(PictureKind::Shown, vector);
        let laid = picture.layout(&pieces).unwrap();
        let actual = laid.figures.map(|placed| Column {
            figure: placed.figure,
            column: placed.at.x,
        });
        same("layout", Some(expected), &actual, problems);
    }
}

fn same<T: PartialEq + core::fmt::Debug>(
    what: &str,
    expected: Option<T>,
    got: &T,
    problems: &mut Vec<String>,
) {
    if let Some(expected_status) = expected.filter(|expected_status| expected_status != got) {
        problems.push(format!("{what}: expected {expected_status:?}, got {got:?}"));
    }
}

fn check_cuts(vector: &CountdownVector, content: &Content, problems: &mut Vec<String>) {
    if let Some(cuts) = &vector.cuts {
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
}

fn check(vector: &CountdownVector) -> Vec<String> {
    let mut problems = Vec::new();
    let content = Content::of(vector);
    check_layout(vector, &content, &mut problems);
    check_cuts(vector, &content, &mut problems);
    if vector.cuts.is_none() {
        check_picture(vector, &content, &mut problems);
    }
    problems
}

fn check_picture(vector: &CountdownVector, content: &Content, problems: &mut Vec<String>) {
    let kind = vector.picture.unwrap_or(PictureKind::Shown);
    let from = SlotsUsed(vector.start.unwrap_or(0));
    let run = run(picture_of(kind, vector), content, from);
    check_reads(kind, &run, problems);
    check_answer(vector, &run, problems);
    if let (Some(before), Some(expected)) = (&vector.prepared_before, &vector.prepared) {
        let after = prepared_after(before, &run.answer);
        same("prepared", Some(Some(expected.clone())), &after, problems);
    }
}

fn labelled_problems(vector: &CountdownVector) -> Vec<String> {
    check(vector)
        .into_iter()
        .map(|problem| format!("{}: {problem}", vector.id))
        .collect()
}

#[test]
fn every_countdown_append_vector_passes() {
    let file: AppendFile = toml::from_str(&vector_file::read("interface-hud").unwrap()).unwrap();
    let failures: Vec<String> = file
        .countdown_append
        .iter()
        .flat_map(labelled_problems)
        .collect();
    assert_eq!(failures.len(), 0, "{}", failures.join("\n"));
}

#[test]
fn incomplete_countdown_cases_are_refused() {
    for bad in [
        "cuts = []",
        "layout = []",
        "layout = [{ figure = { Digit = 10 }, column = 0 }]",
        "writes = [{ slot = 3, column = 4 }]",
        "writes = [{ slot = 3, column = 4, colour = 8 }]",
    ] {
        let input = format!("id = 'incomplete'\nentries = ['CountdownInTheSharedPicture']\n{bad}");
        assert_ne!(
            toml::from_str::<CountdownVector>(&input).err(),
            None,
            "{bad}"
        );
    }
}
