mod observations;

use super::{
    Sources,
    compare::Observation,
    data_failure,
    index::Case,
    intro_sources::{self, Join},
    readers::{self, CutTape, ExpectedCut},
    result::Outcome,
};
use game::production::{
    Production, Rules, SceneContent,
    played::discovery::{
        CutEnd, Discovery, DiscoveryOrder, DiscoveryRequest, DiscoveryState, Frame, Publication,
        RoomView,
    },
    played::intro_rooms::Start,
};

use game::{IntroState, ModeState};
use oracle_record::FrameRecord;
use scenes::discovery::DiscoveryReply;
use types::Pair;

fn word(r: &FrameRecord, at: usize) -> u16 {
    let Some(bytes) = r
        .wram
        .get(at..at.saturating_add(2))
        .and_then(|v| v.try_into().ok())
    else {
        return 0;
    };
    u16::from_le_bytes(bytes)
}

pub(crate) fn completed(previous: &FrameRecord, current: &FrameRecord) -> bool {
    word(current, 0x05b6) != word(previous, 0x05b6)
}

fn input(previous: &FrameRecord, current: &FrameRecord) -> Frame {
    let stage = word(current, 0x1f51);
    let request = if stage == 0xb250 && stage != word(previous, 0x1f51) {
        Some(DiscoveryRequest::StartDiscovery)
    } else if stage == 0xb3f4 && word(current, 0x1a4b) == 0 {
        Some(DiscoveryRequest::FinishDiscovery)
    } else {
        None
    };
    let cut = if completed(previous, current) {
        CutEnd::Finished
    } else {
        CutEnd::Unfinished
    };
    let point = |x, y| Pair {
        x: i32::from(word(current, x).cast_signed()),
        y: i32::from(word(current, y).cast_signed()),
    };
    Frame {
        cut,
        request,
        room: RoomView {
            centre: point(0x0af6, 0x0afa),
            scroll: point(0x0911, 0x0915),
        },
    }
}

pub(crate) fn admit(case: &Case, sources: &Sources) -> Result<readers::AdmittedCase, Outcome> {
    let Some(Join::Discovery { segments }) = &case.intro_join else {
        return Err(data_failure(None, "discovery sources"));
    };
    let window = case.cache_window()?;
    let &first = window.cuts.start();
    let lock = super::read_lock(sources)?;
    let content = super::cartridge::load(&sources.rom)?;
    let assets = content.scenes.discovery;
    let scene =
        Discovery::new(assets).map_err(|_| data_failure(None, "discovery scene admission"))?;
    let records = intro_sources::origin(case, sources, &lock)?;
    let seed = &records.seed;
    if seed.wram.len() != 0x2_0000
        || super::played::intro::waiting_room(&seed.wram)? != Some(Start::Discovery)
        || word(seed, 0x1a57) != 0
        || word(seed, 0x1b39) != 0
        || word(seed, 0x1b37) != 0
    {
        Err(data_failure(
            Some(window.origin),
            "dormant discovery origin",
        ))
    } else {
        Ok(())
    }?;
    let mut inputs = Vec::new();
    let mut expected = Vec::new();
    let mut native = observations::Native::default();
    intro_sources::visit(
        records,
        segments,
        window.cuts.clone(),
        |cut, previous, current| {
            let frame = input(previous, current);
            if (frame.request == Some(DiscoveryRequest::StartDiscovery)) == (cut == first) {
                Ok(())
            } else {
                Err(data_failure(Some(cut), "discovery room opening"))
            }?;
            inputs.push(frame);
            expected.push(
                native
                    .at(previous, current)
                    .transpose()?
                    .ok_or_else(|| data_failure(Some(cut), "discovery native observations"))?,
            );
            Ok(())
        },
    )?;
    admit_cuts(
        DiscoverySetup::full(scene, content.sound.content.effect_bank),
        window.cuts,
        inputs,
        expected,
    )
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum EggStage {
    Absent,
    Waiting,
    Hatching(u16),
    Spent,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HatchObservation {
    pub egg: EggStage,
    pub reply: DiscoveryReply,
}

pub fn replay_hatch(
    scene: Discovery,
    last: u64,
    inputs: Vec<Frame>,
    expected: &[HatchObservation],
) -> Result<super::result::Counts, Outcome> {
    if last == 0 {
        Err(data_failure(None, "empty comparison schedule"))
    } else {
        Ok(())
    }?;
    let input_count = inputs.len();
    let admitted = hatch_admission(scene, last, inputs, expected)?;
    let mut receipt = super::runner::Receipt::default();
    super::runner::run_schedule(
        admitted,
        super::index::Checkpoints::Required,
        None,
        &mut receipt,
    )?;
    let surplus = [
        (input_count, "surplus authored hatch input"),
        (expected.len(), "surplus authored hatch observation"),
    ]
    .into_iter()
    .find(|&(count, _)| count > receipt.counts.cuts);
    match surplus {
        Some((_, source)) => Err(data_failure(last.checked_add(1), source)),
        None => Ok(receipt.counts),
    }
}

fn hatch_admission(
    scene: Discovery,
    last: u64,
    inputs: Vec<Frame>,
    expected: &[HatchObservation],
) -> Result<readers::AdmittedCase, Outcome> {
    let first_missing = u64::try_from(inputs.len().min(expected.len()))
        .map_err(|_| data_failure(None, "hatch comparison schedule length"))?
        .saturating_add(1);
    admit_cuts(
        DiscoverySetup::hatch(scene),
        1..=last.min(first_missing),
        inputs,
        expected
            .iter()
            .copied()
            .map(HatchObservation::cut)
            .collect::<Result<Vec<ExpectedCut>, Outcome>>()?,
    )
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Projection {
    Hatch,
    Full(sound::EffectBank),
}

struct DiscoverySetup {
    scene: Discovery,
    projection: Projection,
}

impl DiscoverySetup {
    const fn full(scene: Discovery, effect_bank: sound::EffectBank) -> Self {
        Self {
            scene,
            projection: Projection::Full(effect_bank),
        }
    }

    const fn hatch(scene: Discovery) -> Self {
        Self {
            scene,
            projection: Projection::Hatch,
        }
    }
}

fn admit_cuts(
    DiscoverySetup { scene, projection }: DiscoverySetup,
    cuts: std::ops::RangeInclusive<u64>,
    inputs: Vec<Frame>,
    expected: Vec<ExpectedCut>,
) -> Result<readers::AdmittedCase, Outcome> {
    let &first = cuts.start();
    let production = Production::admit_scene(
        ModeState::Intro(IntroState::Discovery(Box::new(DiscoveryState::dormant()))),
        SceneContent::Discovery(Box::new(scene)),
        Rules::default(),
    )
    .map_err(|_| data_failure(None, "discovery production admission"))?;
    Ok(readers::AdmittedCase {
        production,
        inputs: readers::InputReader::Discovery(CutTape::new(first, inputs)),
        expected: readers::ExpectedReader::RecordedCuts(CutTape::new(first, expected)),
        actual: readers::ActualReader::Discovery(projection),
        schedule: cuts.collect(),
    })
}

fn room_in_front(record: &FrameRecord) -> Result<Option<Start>, Outcome> {
    if word(record, 0x1a57) == 0 {
        Ok(None)
    } else {
        let picture = super::played::intro::delivery::selected_picture(&record.wram)?;
        Ok(Some(
            if picture == Some(scenes::intro::ScenePicture::Discovery) {
                Start::Discovery
            } else {
                Start::Fight
            },
        ))
    }
}

#[derive(Clone, Default)]
pub(crate) struct Played(observations::Native);

impl Played {
    pub(crate) fn compared(
        &mut self,
        previous: &FrameRecord,
        current: &FrameRecord,
        encounter: (Option<&DiscoveryState>, Option<&Discovery>),
    ) -> Result<super::compare::ObservationLanes<Vec<Observation>>, Outcome> {
        if room_in_front(previous)? != Some(Start::Discovery)
            && room_in_front(current)? != Some(Start::Discovery)
        {
            Ok(super::compare::ObservationLanes {
                expected: Vec::new(),
                actual: Vec::new(),
            })
        } else {
            self.discovery_lanes(previous, current, encounter)
        }
    }

    fn discovery_lanes(
        &mut self,
        previous: &FrameRecord,
        current: &FrameRecord,
        (state, scene): (Option<&DiscoveryState>, Option<&Discovery>),
    ) -> Result<super::compare::ObservationLanes<Vec<Observation>>, Outcome> {
        let expected = self
            .0
            .compared_state(previous, current)
            .ok_or_else(|| data_failure(None, "played discovery native observations"))?
            .fields()?;
        if super::played::platform::finished(current) {
            let dormant = DiscoveryState::dormant();
            let actual =
                observations::state(state.unwrap_or(&dormant), scene.map(Discovery::scene))
                    .ok_or_else(|| data_failure(None, "played discovery picture position"))?
                    .fields()?;
            Ok(super::compare::ObservationLanes { expected, actual })
        } else {
            Ok(super::compare::ObservationLanes {
                expected: Vec::new(),
                actual: Vec::new(),
            })
        }
    }
}

struct PublicationStatus {
    reply: DiscoveryReply,
    room: actors::clock::Participation,
}

impl PublicationStatus {
    const fn observed(output: Option<&Publication>) -> Self {
        match output {
            Some(&Publication { reply, room, .. }) => Self { reply, room },
            None => Self {
                reply: DiscoveryReply::Playing,
                room: actors::clock::Participation::Skipped,
            },
        }
    }
}

pub(crate) fn actual(
    prod: &Production,
    projection: &Projection,
    output: Option<&Publication>,
) -> Result<Vec<Observation>, Outcome> {
    let Some(ModeState::Intro(IntroState::Discovery(state))) = prod.world().mode.as_ref() else {
        return Err(data_failure(None, "discovery owned state"));
    };
    let content = prod.content();
    let Some(SceneContent::Discovery(scene)) = &content.scene else {
        return Err(data_failure(None, "discovery content"));
    };
    match projection {
        Projection::Full(bank) => actual_fields(state, scene, output, bank),
        Projection::Hatch => {
            let mut fields = observations::state(state, Some(scene.scene()))
                .ok_or_else(|| data_failure(None, "discovery picture position"))?
                .fields()?;
            let status = PublicationStatus::observed(output);
            fields.push(observations::page_three(status.reply)?);
            Ok(fields)
        }
    }
}

fn actual_fields(
    state: &DiscoveryState,
    scene: &Discovery,
    output: Option<&Publication>,
    bank: &sound::EffectBank,
) -> Result<Vec<Observation>, Outcome> {
    let mut fields = observations::state(state, Some(scene.scene()))
        .ok_or_else(|| data_failure(None, "discovery picture position"))?
        .fields()?;
    let sounds = output
        .into_iter()
        .flat_map(|o| &o.sounds)
        .map(|&offer| super::sender_offer::opening(bank, offer))
        .collect::<Result<Vec<super::sender_offer::OpeningCue>, Outcome>>()?
        .into_iter();
    let status = PublicationStatus::observed(output);
    fields.extend(observations::effects(sounds, status.reply, status.room)?);
    fields.push(observations::drawn_picture(output)?);
    Ok(fields)
}

#[cfg(test)]
#[derive(Clone, Copy)]
pub(crate) struct WitnessFrame<'a> {
    pub state: &'a DiscoveryState,
    pub scene: &'a Discovery,
    pub bank: &'a sound::EffectBank,
    pub report: &'a game::production::played::front_end::FrameReport,
    pub caret_figure: &'a render::sprite::SpriteFigure,
    pub cut: u64,
}

#[cfg(test)]
#[derive(Default)]
pub(crate) struct PlayedWitness(observations::Native);

#[cfg(test)]
impl PlayedWitness {
    pub(crate) fn check(
        &mut self,
        previous: &FrameRecord,
        current: &FrameRecord,
        frame: WitnessFrame<'_>,
    ) -> Result<(), Outcome> {
        let WitnessFrame {
            state,
            scene,
            bank,
            report,
            caret_figure,
            cut,
        } = frame;
        let publication = report.discovery.as_ref();
        let expected_offers = publication
            .into_iter()
            .flat_map(|moment| moment.sounds.iter().copied());
        let sent = report.sounds.iter().filter_map(discovery_offer);
        assert!(sent.eq(expected_offers), "discovery sent sounds at {cut}");
        let expected = self
            .0
            .at(previous, current)
            .transpose()?
            .ok_or_else(|| data_failure(Some(cut), "native discovery cut"))?;
        let actual = actual_fields(state, scene, publication, bank)?;
        super::compared(cut, &expected.fields, &actual)?;
        if let Some(picture) = publication {
            observations::check_caret(cut, current, picture, caret_figure)?;
        }
        Ok(())
    }
}

#[cfg(test)]
const fn discovery_offer(
    offer: &game::production::played::front_end::Sound,
) -> Option<sound::EffectOffer> {
    let game::production::played::front_end::Sound::Effect(effect) = offer else {
        return None;
    };
    if matches!(
        effect.cue,
        sound::CueId::DiscoveryHatch | sound::CueId::DiscoveryCry
    ) {
        Some(*effect)
    } else {
        None
    }
}
