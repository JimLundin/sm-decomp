use enum_map::EnumMap;
use hud::{
    CountdownArt, CountdownContribution, CountdownPicture, CountdownRefusal, Digit, Figure, Flip,
    Pair, PicturePlace, TimeLeft,
};
use render::budget::{Pieces, Placement, Placing, Rules, SlotsUsed};
use render::piece::PieceOffset;
use render::sprite::{
    PlanePosition, SpriteColours, SpriteDrawRequest, SpriteFigure, SpriteFrameInputs,
    SpriteFrameOrder, SpriteLayer, SpriteLook, SpritePicture, SpritePiece, SpritePriority,
    SpriteRequestOutcome, SpriteSize, contribution,
};
use render::{ColourOwner, OwnerSets, SpriteSet};
use serde::Deserialize;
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
#[serde(deny_unknown_fields)]
pub(crate) struct CountdownVector {
    id: String,
    entries: Vec<String>,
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
#[serde(deny_unknown_fields)]
struct CutIn {
    picture: PictureKind,
    prepared: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputPieceIn {
    colour: SpriteSet,
    size: SpriteSize,
    flip: Flip,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct OutputPieceIn {
    column: u16,
    row: u8,
    picture: SpritePicture,
    colour: SpriteSet,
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
    colour: SpriteSet,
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
            colour_row: SpriteSet::new(INVENTED_OWN_ROW).unwrap(),
            priority: SpritePriority::BEHIND_ALL,
            flip: Flip::None,
        },
    }
}

#[derive(Debug)]
enum ContentOverflow {
    Time,
    Digit,
}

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
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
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
    .ok_or(match figure {
        Figure::Time => ContentOverflow::Time,
        Figure::Digit(_) => ContentOverflow::Digit,
    })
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

pub(crate) const REFERENCE_SETS: OwnerSets = OwnerSets {
    beam: SpriteSet::FIRST,
    suit: SpriteSet::FIRST,
    flashing: SpriteSet::FIRST,
    common: SpriteSet::of::<5>(),
    actors_by_number: Vec::new(),
};

#[test]
fn every_countdown_piece_follows_the_common_set_assignment() {
    let art = Content::OnePieceEach.resolve().unwrap();
    let [x, y] = MIDDLE;
    let picture = CountdownPicture::Shown {
        place: PicturePlace::new(Pair { x, y }).unwrap(),
        time: TimeLeft::new(0, 0, 0).unwrap(),
    };
    for common in [SpriteSet::of::<5>(), SpriteSet::of::<3>()] {
        let sets = OwnerSets {
            common,
            ..REFERENCE_SETS
        };
        let contribution = picture
            .sprite_contribution(
                || Ok::<_, ContentOverflow>(&art),
                SpriteFrameInputs {
                    rules: RULES,
                    sets: &sets,
                },
                SlotsUsed::NONE,
            )
            .unwrap();
        let colours: Vec<SpriteSet> = match contribution {
            CountdownContribution::Placed(placed) => placed
                .writes
                .iter()
                .map(|piece| piece.look.colour_row)
                .collect(),
            CountdownContribution::Kept | CountdownContribution::Absent => Vec::new(),
        };
        assert_eq!(colours, [common; hud::FIGURES]);
    }
}

fn run(picture: CountdownPicture, content: &Content, from: SlotsUsed) -> Run {
    let mut art = ArtRead::Unread;
    let answer = picture.sprite_contribution(
        || art.read(content),
        SpriteFrameInputs {
            rules: RULES,
            sets: &REFERENCE_SETS,
        },
        from,
    );
    Run { answer, art }
}

impl ArtRead {
    fn read(&mut self, content: &Content) -> Result<CountdownArt, ContentOverflow> {
        *self = Self::Read;
        content.resolve()
    }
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

fn check_reads(kind: PictureKind, run: &Run) -> Option<String> {
    let expected = match kind {
        PictureKind::Kept => ArtRead::Unread,
        PictureKind::Absent | PictureKind::Shown => ArtRead::Read,
    };
    same(&format!("{kind:?}'s art"), Some(expected), &run.art)
}

fn check_answer(vector: &CountdownVector, run: &Run) -> Vec<String> {
    let expected = match vector.refusal {
        None => AnswerKind::Accepted,
        Some(refusal) => AnswerKind::Refused(refusal),
    };
    let refusal = if answer_kind(&run.answer) == expected {
        None
    } else {
        Some(refusal_problem(vector, run))
    };
    let start = vector.start.unwrap_or(0);
    let answered = match &run.answer {
        Ok(CountdownContribution::Placed(placed)) => check_placed(vector, placed),
        Ok(CountdownContribution::Kept | CountdownContribution::Absent) | Err(_) => [
            same("written pieces", vector.writes.as_deref(), &[].as_slice()),
            same("next", vector.next, &start),
        ]
        .into_iter()
        .flatten()
        .collect(),
    };
    refusal.into_iter().chain(answered).collect()
}

fn refusal_problem(vector: &CountdownVector, run: &Run) -> String {
    format!(
        "expected refusal {:?}, got {:?}",
        vector.refusal, run.answer
    )
}

#[derive(Debug, PartialEq)]
struct RequestPicture {
    request: render::sprite::SpriteRequestIndex,
    picture: SpritePicture,
}

const fn admitted_cap(outcome: &SpriteRequestOutcome) -> Option<u16> {
    match outcome {
        &SpriteRequestOutcome::Admitted {
            capped: Pieces(capped),
            ..
        } => Some(capped),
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
            column: piece.decoded.encoded_position().column,
            colour: piece.look.colour_row,
        })
        .collect()
}

fn check_layout_order(
    names: &[Column; hud::FIGURES],
    placed: &render::sprite::SpriteContribution,
) -> Option<String> {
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
    same("written figures in layout order", Some(expected), &written)
}

fn check_placed(
    vector: &CountdownVector,
    placed: &render::sprite::SpriteContribution,
) -> Vec<String> {
    let writes = placed_writes(placed);
    let unshown = placed
        .outcomes
        .iter()
        .map(admitted_cap)
        .sum::<Option<u16>>()
        .expect("each countdown request is admitted");
    let next = placed.next().count();
    [
        same(
            "written pieces",
            vector.writes.as_deref(),
            &writes.as_slice(),
        ),
        same("unshown", vector.unshown, &unshown),
        same("next", vector.next, &next),
        vector
            .layout
            .as_ref()
            .and_then(|names| check_layout_order(names, placed)),
        vector
            .output_piece
            .as_ref()
            .and_then(|output| check_output(output, placed)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn check_output(
    output: &OutputPieceIn,
    placed: &render::sprite::SpriteContribution,
) -> Option<String> {
    match placed.writes.first() {
        None => Some("the normalised piece was not written".into()),
        Some(piece) => {
            let look = piece.look;
            let PlanePosition { column, row } = piece.decoded.encoded_position();
            let got = &OutputPieceIn {
                column,
                row,
                picture: look.picture,
                colour: look.colour_row,
                priority: look.priority,
                size: look.size,
                flip: look.flip,
            };
            same("output piece", Some(output), &got)
        }
    }
}

fn check_layout(vector: &CountdownVector, content: &Content) -> Option<String> {
    let expected = vector.layout?;
    let pieces = content.resolve().unwrap().pieces();
    let picture = picture_of(PictureKind::Shown, vector);
    let laid = picture.layout(&pieces).unwrap();
    let actual = laid.figures.map(|placed| Column {
        figure: placed.figure,
        column: placed.at.x,
    });
    same("layout", Some(expected), &actual)
}

fn same<T: PartialEq + core::fmt::Debug>(
    what: &str,
    expected: Option<T>,
    got: &T,
) -> Option<String> {
    expected
        .filter(|expected_status| expected_status != got)
        .map(|expected_status| format!("{what}: expected {expected_status:?}, got {got:?}"))
}

struct Cutting {
    prepared: String,
    problems: Vec<String>,
}

impl Cutting {
    fn cut(self, vector: &CountdownVector, content: &Content, cut: &CutIn) -> Self {
        let run = run(picture_of(cut.picture, vector), content, SlotsUsed::NONE);
        let read = check_reads(cut.picture, &run);
        let prepared = prepared_after(&self.prepared, &run.answer).unwrap_or_default();
        let shown = same("prepared", Some(cut.prepared.as_str()), &prepared.as_str());
        Self {
            problems: self.problems.into_iter().chain(read).chain(shown).collect(),
            prepared,
        }
    }
}

fn check_cuts(vector: &CountdownVector, content: &Content) -> Vec<String> {
    let start = Cutting {
        prepared: vector.prepared_before.clone().unwrap_or_default(),
        problems: Vec::new(),
    };
    vector
        .cuts
        .iter()
        .flatten()
        .fold(start, |cutting, cut| cutting.cut(vector, content, cut))
        .problems
}

fn check(vector: &CountdownVector) -> Vec<String> {
    let content = Content::of(vector);
    let layout = check_layout(vector, &content);
    let cuts = check_cuts(vector, &content);
    let picture = match vector.cuts {
        None => check_picture(vector, &content),
        Some(_) => Vec::new(),
    };
    layout.into_iter().chain(cuts).chain(picture).collect()
}

fn check_picture(vector: &CountdownVector, content: &Content) -> Vec<String> {
    let kind = vector.picture.unwrap_or(PictureKind::Shown);
    let from = SlotsUsed::restore(RULES, vector.start.unwrap_or(0)).unwrap();
    let run = run(picture_of(kind, vector), content, from);
    let read = check_reads(kind, &run);
    let answer = check_answer(vector, &run);
    let prepared = match (&vector.prepared_before, &vector.prepared) {
        (Some(before), Some(expected)) => same(
            "prepared",
            Some(Some(expected.clone())),
            &prepared_after(before, &run.answer),
        ),
        _ => None,
    };
    read.into_iter().chain(answer).chain(prepared).collect()
}

fn labelled_problems(vector: &CountdownVector) -> Vec<String> {
    check(vector)
        .into_iter()
        .map(|problem| format!("{}: {problem}", vector.id))
        .collect()
}

#[test]
fn every_countdown_append_vector_passes() {
    let file = crate::convert::load().unwrap();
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

fn shown_picture() -> CountdownPicture {
    CountdownPicture::Shown {
        place: PicturePlace::new(Pair { x: 128, y: 80 }).unwrap(),
        time: TimeLeft::new(12, 34, 56).unwrap(),
    }
}

#[derive(Debug, PartialEq, Eq)]
struct MissingArt;

struct ArtCounter {
    reads: u8,
}

impl ArtCounter {
    fn lookup(&mut self) -> Result<CountdownArt, MissingArt> {
        self.reads = self.reads.strict_add(1);
        Err(MissingArt)
    }
}

#[test]
fn requests_read_art_once_unless_kept() {
    for (picture, expected_reads) in [
        (CountdownPicture::Kept, 0),
        (CountdownPicture::Absent, 1),
        (shown_picture(), 1),
    ] {
        let mut counter = ArtCounter { reads: 0 };
        let result = picture.sprite_requests(|| counter.lookup());
        assert_eq!(counter.reads, expected_reads);
        let expected = match picture {
            CountdownPicture::Kept => Ok(None),
            CountdownPicture::Absent | CountdownPicture::Shown { .. } => {
                Err(CountdownRefusal::Art(MissingArt))
            }
        };
        assert_eq!(result, expected);
    }
    let absent = CountdownPicture::Absent.sprite_requests(|| Content::OnePieceEach.resolve());
    assert_eq!(absent.unwrap(), Some(Vec::new()));
}

#[test]
fn requests_refuse_excess_total_before_placement() {
    let art = Content::Counts {
        time: usize::from(u16::MAX),
        digits: EnumMap::from_fn(|_| 1),
    }
    .resolve()
    .unwrap();
    let result = shown_picture().sprite_requests(|| Ok::<_, MissingArt>(&art));
    assert_eq!(result, Err(CountdownRefusal::TooManyPieces));
}

fn expected_request(x: i16, figure: SpriteFigure) -> SpriteDrawRequest {
    SpriteDrawRequest {
        colours: SpriteColours::Owner(ColourOwner::Common),
        ..SpriteDrawRequest::unclipped(
            SpriteLayer::Countdown,
            figure,
            Pair { x, y: 80 },
            Placing::Capped,
        )
    }
}

struct ExpectedRow {
    x: i16,
    number: u16,
}

impl ExpectedRow {
    fn request(self) -> SpriteDrawRequest {
        let piece = plain_piece(SpritePicture::new(self.number).unwrap());
        let figure = SpriteFigure::new(Vec::from([piece]), Vec::new()).unwrap();
        expected_request(self.x, figure)
    }
}

#[test]
fn requests_keep_the_word_and_each_digit_in_layout_order() {
    let art = Content::OnePieceEach.resolve().unwrap();
    let requests = shown_picture()
        .sprite_requests(|| Ok::<_, MissingArt>(&art))
        .unwrap()
        .unwrap();
    let expected = [
        ExpectedRow { x: 128, number: 10 },
        ExpectedRow { x: 100, number: 1 },
        ExpectedRow { x: 108, number: 2 },
        ExpectedRow { x: 124, number: 3 },
        ExpectedRow { x: 132, number: 4 },
        ExpectedRow { x: 148, number: 5 },
        ExpectedRow { x: 156, number: 6 },
    ];
    assert_eq!(requests, Vec::from(expected.map(ExpectedRow::request)));
    compare_placement(&art, &requests);
}

fn compare_placement(art: &CountdownArt, requests: &[SpriteDrawRequest]) {
    let sets = OwnerSets {
        common: SpriteSet::of::<3>(),
        ..REFERENCE_SETS
    };
    let inputs = SpriteFrameInputs {
        rules: RULES,
        sets: &sets,
    };
    let order = SpriteFrameOrder::only(SpriteLayer::Countdown);
    for raw in [3, RULES.slots.slots().strict_sub(2)] {
        let from = SlotsUsed::restore(RULES, raw).unwrap();
        let expected = contribution(inputs, &order, from, requests).unwrap();
        let actual = shown_picture().sprite_contribution(|| Ok::<_, MissingArt>(art), inputs, from);
        assert_eq!(actual, Ok(CountdownContribution::Placed(expected)));
    }
}

#[test]
fn empty_figures_still_make_seven_requests_and_a_placed_contribution() {
    let art = CountdownArt {
        time: SpriteFigure::EMPTY,
        digits: EnumMap::from_fn(no_digit_art),
    };
    let requests = shown_picture()
        .sprite_requests(|| Ok::<_, MissingArt>(&art))
        .unwrap()
        .unwrap();
    assert_eq!(
        requests,
        Vec::from(
            [128, 100, 108, 124, 132, 148, 156].map(|x| expected_request(x, SpriteFigure::EMPTY))
        )
    );
    compare_placement(&art, &requests);
}
