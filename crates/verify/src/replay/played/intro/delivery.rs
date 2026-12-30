use crate::replay::played::rows::{Playback, Replay};
use flow::modes::OpeningMusicState;

use super::{
    BABY_COUNT, BABY_LIST, BABY_TIMER, BABY_X, BABY_Y, Baby, Cursor, IntroStage, Outcome, Pair,
    Pan, Reading, ScriptPlace, Times, Wrapping, data_failure, hold, source, step_at, word,
};

const SCENE_TILEMAP: super::WramWord = super::WramWord {
    name: "CINEMATIC_SCENE_TILEMAP",
    offset: 0x58,
};
const HORIZONTAL: super::WramWord = super::WramWord {
    name: "CINEMATIC_BG1_X",
    offset: 0x1993,
};

pub(crate) fn next_part(part: super::Part, wram: &[u8]) -> Result<super::Part, Outcome> {
    use super::Part::{Delivery, Flashback, LastPages};
    let background = word(wram, SCENE_TILEMAP)? & 0xff;
    Ok(
        match (part, word(wram, source::CINEMATIC_ACTIVE)?, background) {
            (Flashback, 0xb250, 0x54) | (Delivery, 0xb2d2, 0x58) => Delivery,
            (super::Part::Opening, 0xb250, _) => Flashback,
            (Delivery, 0xb2d2, _) => LastPages,
            _ => part,
        },
    )
}

pub(crate) fn selected_picture(wram: &[u8]) -> Result<Option<ScenePicture>, Outcome> {
    Ok(match word(wram, SCENE_TILEMAP)? & 0xff {
        0x54 => Some(ScenePicture::Discovery),
        0x58 => Some(ScenePicture::Delivery),
        0x5c => Some(ScenePicture::Examination),
        _ => None,
    })
}

pub(crate) fn stage(wram: &[u8]) -> Result<IntroStage, Outcome> {
    use IntroStage::{
        Delivery, Discovery, IntoDelivery, IntoDiscovery, OutOfDelivery, OutOfDiscovery,
        PageFourPending, PageFourWaits, PageThreePending, PageThreeWaits, PageTwoWaits, Text,
        ToScene,
    };
    let background = word(wram, SCENE_TILEMAP)? & 0xff;
    match word(wram, source::CINEMATIC_ACTIVE)? {
        0xaf6c => Ok(PageTwoWaits),
        0xb250 => Ok(IntoDiscovery),
        0xb370 => Ok(PageThreePending),
        0xb3f4 => Ok(OutOfDiscovery),
        0xb0f2 => Ok(PageThreeWaits),
        0xb381 => Ok(PageFourPending),
        0xb458 => Ok(OutOfDelivery),
        0xb123 => Ok(PageFourWaits),
        0xb2d2 => Ok(match background {
            0x58 => IntoDelivery,
            _ => ToScene,
        }),
        0xa391 => match word(wram, super::TO_TEXT_COUNT)? {
            u16::MAX => Ok(Text),
            _ => Ok(match background {
                0x58 => Delivery,
                _ => Discovery,
            }),
        },
        _ => Err(data_failure(
            None,
            "played intro discovery and delivery stage",
        )),
    }
}

pub(crate) const fn has_return_count(stage: IntroStage) -> bool {
    matches!(
        stage,
        IntroStage::PageTwoWaits
            | IntroStage::OutOfDiscovery
            | IntroStage::PageThreeWaits
            | IntroStage::OutOfDelivery
            | IntroStage::PageFourWaits
            | IntroStage::Text
    )
}

pub(crate) fn pan(wram: &[u8]) -> Result<Pan, Outcome> {
    Pan::new(word(wram, HORIZONTAL)?).ok_or_else(|| data_failure(None, "played intro pan"))
}

pub(crate) fn baby(
    reading: &Reading,
    wram: &[u8],
    stage: IntroStage,
) -> Result<Option<Baby>, Outcome> {
    if matches!(
        stage,
        IntroStage::IntoDelivery
            | IntroStage::Delivery
            | IntroStage::PageFourPending
            | IntroStage::OutOfDelivery
            | IntroStage::ToScene
    ) {
        listed_baby(reading, wram, stage)
    } else {
        Ok(None)
    }
}

fn listed_baby(reading: &Reading, wram: &[u8], stage: IntroStage) -> Result<Option<Baby>, Outcome> {
    match word(wram, BABY_LIST)? {
        0 => Ok(None),
        list => placed_baby(reading, wram, stage, list).map(Some),
    }
}

fn placed_baby(
    reading: &Reading,
    wram: &[u8],
    stage: IntroStage,
    list: u16,
) -> Result<Baby, Outcome> {
    let places = if stage == IntroStage::ToScene {
        &reading.places.baby
    } else {
        &reading.places.delivery
    };
    let count = word(wram, BABY_COUNT)?;
    Ok(Baby {
        place: Pair {
            x: Wrapping(word(wram, BABY_X)?),
            y: Wrapping(word(wram, BABY_Y)?),
        },
        script: ScriptPlace {
            script: places.script(),
            cursor: Cursor {
                at: step_at(places, list)?,
                hold: hold(wram, BABY_TIMER)?,
                counter: Times::new(count).filter(|_| count < 10),
            },
        },
    })
}

use super::{
    PalettePublication, Part, Scenes, View, brightness, brightness_of, event_observation, intro,
    is_finished, observations, published_palette, shown,
};
use crate::replay::compare::Observation;
use crate::replay::index::{Borrowed, Case, Start};
use crate::replay::played::{open_rows, read_lock};
use crate::replay::readers::ExpectedCut;
use crate::replay::{Sources, compared, runner};
use game::production::played::intro::{EncounterReplies, ScriptCut, ScriptTurn};
use game::production::{
    Production, ProductionFault, Rules, SceneContent, SceneFrame, SceneOutputs, Unsupported,
};
use game::{IntroState, ModeState};
use oracle_record::FrameRecord;
use scenes::intro::{
    DiscoveryReply, DiscoveryRequest, IntroEvent, IntroReport, PictureLayout, ScenePicture,
    TextTiles,
};

const EGG_SCRIPT: super::WramWord = super::WramWord {
    name: "DISCOVERY_EGG_INSTRUCTION",
    offset: 0x1b39,
};
const EGG_HOLD: super::WramWord = super::WramWord {
    name: "DISCOVERY_EGG_HOLD",
    offset: 0x1b79,
};

pub(super) fn reply(
    began: &FrameRecord,
    current: &FrameRecord,
) -> Result<EncounterReplies, Outcome> {
    let discovery = if word(&began.wram, EGG_SCRIPT)? == 0xcb91
        && word(&began.wram, EGG_HOLD)? == 1
        && word(&current.wram, EGG_SCRIPT)? == 0xcb9b
    {
        DiscoveryReply::PageThreeReady
    } else {
        DiscoveryReply::Playing
    };
    Ok(EncounterReplies {
        fight: scenes::intro::FightReply::Fighting,
        discovery,
    })
}

const fn discovery_start() -> [IntroEvent; 3] {
    [
        IntroEvent::PictureSelected(ScenePicture::Discovery),
        IntroEvent::Layout(PictureLayout::SplitBlend),
        IntroEvent::Discovery(DiscoveryRequest::StartDiscovery),
    ]
}

struct Publications {
    events: Vec<IntroEvent>,
    palette: PalettePublication,
}

impl Publications {
    fn observed(
        &self,
        palette: &render::Palette,
        wram: &[u8],
    ) -> Result<Vec<Observation>, Outcome> {
        confirm_publications(&self.events, wram)?;
        let published = if self.palette == PalettePublication::Published {
            Some(palette)
        } else {
            None
        };
        publications(&self.events, published)
    }
}

impl Publications {
    const fn published(events: Vec<IntroEvent>) -> Self {
        Self {
            events,
            palette: PalettePublication::Published,
        }
    }

    const fn during_fade(palette: PalettePublication, events: Vec<IntroEvent>) -> Self {
        Self { events, palette }
    }
}

fn publications_for(cut: super::FlashbackCut, stage: IntroStage) -> Publications {
    use IntroStage::{
        IntoDelivery, IntoDiscovery, OutOfDelivery, OutOfDiscovery, PageFourPending, PageFourWaits,
        PageThreePending, PageThreeWaits, PageTwoWaits, ToScene,
    };
    use PictureLayout::SplitBlend;
    match (cut.stage, stage) {
        (PageTwoWaits, IntoDiscovery) => Publications::published(discovery_start().to_vec()),
        (PageThreePending, OutOfDiscovery) | (PageFourPending, OutOfDelivery) => {
            Publications::published(Vec::from([
                IntroEvent::Layout(SplitBlend),
                IntroEvent::TextUpdates(TextTiles::Resumed),
            ]))
        }
        (PageThreeWaits, IntoDelivery) => Publications::published(Vec::from([
            IntroEvent::PictureSelected(ScenePicture::Delivery),
            IntroEvent::Layout(SplitBlend),
        ])),
        (PageFourWaits, ToScene) => Publications::published(Vec::from([
            IntroEvent::PictureSelected(ScenePicture::Examination),
            IntroEvent::Layout(SplitBlend),
        ])),
        _ => faded_publications(cut, stage),
    }
}

fn faded_publications(
    super::FlashbackCut { stage: from, count }: super::FlashbackCut,
    stage: IntroStage,
) -> Publications {
    use IntroStage::{
        Delivery, Discovery, IntoDelivery, IntoDiscovery, OutOfDelivery, OutOfDiscovery,
        PageFourPending, PageThreePending, Text,
    };
    use PictureLayout::{PlainScene, PlainText};
    let fade = if matches!(
        from,
        IntoDiscovery | IntoDelivery | OutOfDiscovery | OutOfDelivery
    ) && count % 4 == 0
    {
        PalettePublication::Published
    } else {
        PalettePublication::Held
    };
    let events = match (from, stage, count) {
        (IntoDiscovery, Discovery, _) | (IntoDelivery, Delivery, _) => {
            Vec::from([IntroEvent::TextCleared, IntroEvent::Layout(PlainScene)])
        }
        (Discovery, PageThreePending, _) | (Delivery, PageFourPending, _) => {
            Vec::from([IntroEvent::TextUpdates(TextTiles::Paused)])
        }
        (OutOfDiscovery, OutOfDiscovery, 1) => {
            Vec::from([IntroEvent::Discovery(DiscoveryRequest::FinishDiscovery)])
        }
        (OutOfDiscovery | OutOfDelivery, Text, _) => Vec::from([IntroEvent::Layout(PlainText)]),
        _ => Vec::new(),
    };
    Publications::during_fade(fade, events)
}

const TEXT_UPDATES: super::WramWord = super::WramWord {
    name: "CINEMATIC_TEXT_UPDATE",
    offset: 0x19f3,
};

fn confirm_publications(events: &[IntroEvent], wram: &[u8]) -> Result<(), Outcome> {
    for &event in events {
        confirm_publication(event, wram)?;
    }
    Ok(())
}

fn confirm_publication(event: IntroEvent, wram: &[u8]) -> Result<(), Outcome> {
    let mirror = || data_failure(None, "delivery publication mirror");
    match event {
        IntroEvent::Layout(layout) => {
            let Blend { main, sub } = blend(layout);
            if wram.get(0x69) == Some(&main) && wram.get(0x6b) == Some(&sub) {
                Ok(())
            } else {
                Err(mirror())
            }
        }
        IntroEvent::PictureSelected(scene) => {
            if selected_picture(wram)? == Some(scene) {
                Ok(())
            } else {
                Err(mirror())
            }
        }
        IntroEvent::TextUpdates(tiles) => {
            if text_tiles(word(wram, TEXT_UPDATES)?) == tiles {
                Ok(())
            } else {
                Err(mirror())
            }
        }
        IntroEvent::Discovery(request) => {
            if discovery(word(wram, super::FIGHT_VISIBILITY)?) == request {
                Ok(())
            } else {
                Err(mirror())
            }
        }
        IntroEvent::TextCleared
        | IntroEvent::Effect(_)
        | IntroEvent::EquipmentSet(_)
        | IntroEvent::Flashback(_)
        | IntroEvent::FlashingLightsBegin => Ok(()),
    }
}

struct Blend {
    main: u8,
    sub: u8,
}

const fn blend(layout: PictureLayout) -> Blend {
    match layout {
        PictureLayout::SplitBlend => Blend { main: 6, sub: 17 },
        PictureLayout::PlainScene | PictureLayout::PlainFight => Blend { main: 21, sub: 0 },
        PictureLayout::PlainText => Blend { main: 22, sub: 0 },
    }
}

const fn discovery(visibility: u16) -> DiscoveryRequest {
    if visibility == 0 {
        DiscoveryRequest::FinishDiscovery
    } else {
        DiscoveryRequest::StartDiscovery
    }
}

const fn text_tiles(updates: u16) -> TextTiles {
    if updates & 0x8000 == 0 {
        TextTiles::Paused
    } else {
        TextTiles::Resumed
    }
}

fn publications(
    events: &[IntroEvent],
    palette: Option<&render::Palette>,
) -> Result<Vec<Observation>, Outcome> {
    let announced = [
        event_observation(events)?,
        PalettePublication::of(palette).observation()?,
    ];
    let published = super::PaletteRows::PUBLISHED;
    Ok(announced
        .into_iter()
        .chain(
            palette
                .into_iter()
                .flat_map(|colours| published.map(|rows| published_palette(colours, rows))),
        )
        .collect())
}

pub(crate) fn run(
    case: &Case<Borrowed>,
    sources: &Sources,
    result: &mut runner::Receipt,
) -> Result<(), Outcome> {
    let Start::CacheCut { frame: start } = case.start else {
        return Err(data_failure(None, "delivery seed"));
    };
    let lock = read_lock(sources)?;
    let mut rows = open_rows(sources, &lock, &case.row)?;
    let previous = rows.record(start)?;
    let Scenes {
        content,
        mut reading,
    } = Scenes::import(&sources.rom, Part::Delivery)?;
    let state = reading
        .page_seed(&previous, IntroStage::PageTwoWaits)
        .map_err(|outcome| crate::replay::played::at(start, outcome))?;
    let live = delivery_production(start, state, &previous, content)?;
    let controller = super::Controller::seeded(&previous.wram)?;
    let mut run = DeliveryRun {
        live,
        reading,
        began: previous.clone(),
        start,
    };
    let mut replay = Replay::new(Playback::new(
        previous,
        controller,
        start.saturating_add(1)..=case.end.cut_inclusive,
    ));
    for cut in replay.cuts() {
        run.cut(replay.turn_at(&mut rows, cut)?, result)?;
    }
    Ok(())
}

fn delivery_production(
    start: u64,
    state: intro::State,
    previous: &FrameRecord,
    content: scenes::intro::IntroContent,
) -> Result<Production, Outcome> {
    Production::admit_scene(
        ModeState::Intro(IntroState::Script(Box::new(super::playback(
            state, previous,
        )?))),
        SceneContent::Intro(Box::new(content), Box::new(super::music_request::bank()?)),
        Rules {
            intro: super::RULES,
            ..Rules::default()
        },
    )
    .map_err(|_| data_failure(Some(start), "delivery scene admission"))
}

struct DeliveryRun {
    live: Production,
    reading: Reading,
    began: FrameRecord,
    start: u64,
}

impl DeliveryRun {
    fn music(&self, cut: u64) -> Result<Observation, Outcome> {
        super::indexed::music(delivery(&self.live, cut)?.opening.music())
    }

    fn cut(
        &mut self,
        turn: &crate::replay::played::rows::Turn,
        result: &mut runner::Receipt,
    ) -> Result<(), Outcome> {
        let cut = turn.cut;
        let current = &turn.current;
        let delivery_state = delivery(&self.live, cut)?;
        let admission = Admission::at(delivery_state, cut, self.start);
        let input = super::InputCut {
            controller: turn.controller,
            began: &self.began,
            previous: &turn.previous,
            current,
        };
        let null = null_observations(delivery_state)?;
        let output = checked_advance(&mut self.live, admission, input, cut)
            .map_err(|outcome| crate::replay::played::at(cut, outcome))?;
        let produced = Projection {
            state: delivery(&self.live, cut)?.scene.clone(),
            report: output,
            admission,
        };
        let Presented {
            expected: projected,
            mut actual,
        } = project(&mut self.reading, input, produced)
            .map_err(|outcome| crate::replay::played::at(cut, outcome))?;
        let expected = super::indexed::with_music(projected, current)
            .map_err(|outcome| crate::replay::played::at(cut, outcome))?;
        actual.push(self.music(cut)?);
        compared(cut, &expected.fields, &actual)?;
        result.record(&expected, &null, cut)?;
        admission.record(result)?;
        if is_finished(current) {
            self.began = current.clone();
        }
        Ok(())
    }
}

fn null_observations(
    delivery_state: &intro::Playback<OpeningMusicState>,
) -> Result<Vec<Observation>, Outcome> {
    let mut null = delivery_observations(
        delivery_state.scene.intro.clone(),
        delivery_state.scene.colours.clone(),
    )?;
    null.extend(publications(&[], None)?);
    null.push(super::indexed::music(delivery_state.opening.music())?);
    Ok(null)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Admission {
    Opening,
    Running,
    Restoring,
}

impl Admission {
    const fn at(delivery_state: &intro::Playback<OpeningMusicState>, cut: u64, start: u64) -> Self {
        if delivery_state.is_interrupted() {
            Self::Restoring
        } else {
            Self::starting(cut, start)
        }
    }

    fn record(self, result: &mut runner::Receipt) -> Result<(), Outcome> {
        result.restored(1)?;
        match self {
            Self::Opening => result.pending(),
            Self::Restoring => result.resumed(),
            Self::Running => Ok(()),
        }
    }

    const fn starting(cut: u64, start: u64) -> Self {
        if cut == start.saturating_add(1) {
            Self::Opening
        } else {
            Self::Running
        }
    }
}

fn delivery(
    production: &Production,
    cut: u64,
) -> Result<&intro::Playback<OpeningMusicState>, Outcome> {
    let Some(ModeState::Intro(IntroState::Script(state))) = production.world().mode.as_ref() else {
        return Err(data_failure(Some(cut), "delivery scene state"));
    };
    Ok(state)
}

fn checked_advance(
    live: &mut Production,
    admission: Admission,
    input: super::InputCut<'_>,
    cut: u64,
) -> Result<Option<Box<IntroReport>>, Outcome> {
    let saved = live
        .save()
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    let mut restored = live
        .restore_from(&saved)
        .map_err(|_| Outcome::CheckpointFailure { cut })?;
    let turn = match admission {
        Admission::Opening => opening_turn(input, cut)?,
        Admission::Restoring => restoring_turn(input, cut)?,
        Admission::Running => super::frame_input(Part::Delivery, input)?,
    };
    let scene_input = SceneFrame::Intro(ScriptCut {
        turn,
        load: flow::modes::MusicLoadTiming::NoReturn,
    });
    let output = live
        .advance(scene_input.into())
        .map_err(|fault| advance_fault(cut, fault))?;
    if restored.advance(scene_input.into()).as_ref() != Ok(&output) || &restored != live {
        Err(Outcome::CheckpointFailure { cut })
    } else {
        Ok(())
    }?;
    let Some(SceneOutputs::Intro(report)) = output.scene else {
        return Err(data_failure(Some(cut), "delivery scene receipt"));
    };
    Ok(report)
}

fn opening_turn(input: super::InputCut<'_>, cut: u64) -> Result<ScriptTurn, Outcome> {
    use scenes::intro::AdvancePress;
    if is_finished(input.current) {
        Err(data_failure(Some(cut), "discovery room work timing"))
    } else {
        Ok(ScriptTurn::Interrupted(if input.controller.pressed == 0 {
            AdvancePress::None
        } else {
            AdvancePress::Any
        }))
    }
}

fn restoring_turn(input: super::InputCut<'_>, cut: u64) -> Result<ScriptTurn, Outcome> {
    if is_finished(input.current) {
        Ok(ScriptTurn::Resume(reply(input.began, input.current)?))
    } else {
        Err(data_failure(Some(cut), "discovery room work timing"))
    }
}

fn advance_fault(cut: u64, fault: ProductionFault) -> Outcome {
    let ProductionFault::Unsupported(Unsupported::Intro(intro_fault)) = fault else {
        return crate::replay::production_failure(cut, fault);
    };
    frame_fault(intro_fault)
}

fn frame_fault(fault: intro::Fault) -> Outcome {
    Outcome::Unsupported {
        cut: None,
        dependency: format!("intro frame {}", crate::replay::failure_text(&fault)),
    }
}

struct Presented {
    expected: ExpectedCut,
    actual: Vec<Observation>,
}

struct Projection {
    state: intro::State,
    report: Option<Box<IntroReport>>,
    admission: Admission,
}

fn project(
    reading: &mut Reading,
    cut: super::InputCut<'_>,
    projection: Projection,
) -> Result<Presented, Outcome> {
    if projection.admission != Admission::Opening && !is_finished(cut.current) {
        Ok(Presented {
            expected: expected_cut(brightness(brightness_of(&cut.current.wram)?)?, Vec::new()),
            actual: brightness(projection.state.intro.brightness)?,
        })
    } else {
        project_delivery(reading, cut, projection)
    }
}

fn project_delivery(
    reading: &mut Reading,
    super::InputCut { began, current, .. }: super::InputCut<'_>,
    Projection {
        state: actual,
        report,
        admission,
    }: Projection,
) -> Result<Presented, Outcome> {
    let prior = reading
        .previous_flashback
        .ok_or_else(|| data_failure(None, "delivery preceding stage"))?;
    let expected = reading.state(&current.wram)?;
    let palette = shown(&current.wram)?;
    let semantics = delivery_observations(expected.clone(), palette.clone())?;
    let mut actual_fields = delivery_observations(actual.intro.clone(), actual.colours)?;
    let delivery_report = report
        .as_deref()
        .ok_or_else(|| data_failure(None, "delivery frame report"))?;
    let mut expected_outputs = admitted_publications(admission, prior, expected.stage)
        .observed(&palette, &current.wram)?;
    let mut actual_outputs =
        publications(&delivery_report.events, delivery_report.colours.as_ref())?;
    if is_clicking_stage(expected.stage) {
        expected_outputs.push(Observation::quantity(
            "intro.clicks",
            i64::from(super::clicks(began, current)?),
        ));
        actual_outputs.push(reported_clicks(delivery_report)?);
    }
    actual_fields.extend(actual_outputs);
    Ok(Presented {
        expected: expected_cut(semantics, expected_outputs),
        actual: actual_fields,
    })
}

fn delivery_observations(
    state: super::IntroState,
    colours: super::Palette,
) -> Result<Vec<Observation>, Outcome> {
    observations(&View {
        part: Part::Delivery,
        state,
        colours,
    })
}

fn admitted_publications(
    admission: Admission,
    prior: super::FlashbackCut,
    stage: IntroStage,
) -> Publications {
    if admission == Admission::Restoring {
        Publications {
            events: Vec::new(),
            palette: PalettePublication::Held,
        }
    } else {
        publications_for(prior, stage)
    }
}

const fn is_clicking_stage(stage: IntroStage) -> bool {
    matches!(
        stage,
        IntroStage::OutOfDiscovery
            | IntroStage::PageThreeWaits
            | IntroStage::OutOfDelivery
            | IntroStage::PageFourWaits
            | IntroStage::Text
    )
}

fn reported_clicks(report: &IntroReport) -> Result<Observation, Outcome> {
    Ok(Observation::quantity(
        "intro.clicks",
        super::count(
            report,
            IntroEvent::Effect(sound::EffectOffer::usual(sound::CueId::IntroClick)),
        )?,
    ))
}

fn expected_cut(semantics: Vec<Observation>, outputs: Vec<Observation>) -> ExpectedCut {
    ExpectedCut {
        semantic_count: semantics.len(),
        output_count: outputs.len(),
        replies: 0,
        fields: semantics.iter().cloned().chain(outputs).collect(),
        semantics,
    }
}
