use game::production::escape_departure::Output as EscapeOutput;
use game::production::escape_departure::State as Escape;
use game::production::played::zebes::Cut;
use game::production::played::zebes::{Colours, Flow, Output, SceneSeed, State};
use game::production::{Production, ProductionFault, ProductionOutputs, Unsupported};
use game::production::{SceneContent, SceneFrame};

use game::state::video::{NmiBatch, Oam, VideoMemory};
use oracle_record::FrameRecord;
use render::light::{FadeCount, ScreenLight};
use scenes::zebes::content::{StarField, SubtitleChoice};
use scenes::zebes::{ColourEffectRequest, ZebesPicture, ZebesStage, ZebesView};
use types::Fixed;
use types::NamedStart;

use super::compare::Observation;
use super::data_failure;
use super::readers::ExpectedCut;
use super::result::Outcome;

const GAME_FLOW: usize = 0x0998;
const SCENE: usize = 0x1f51;
const SCENE_FLOW: u16 = 0x22;
const LOADING_FLOW: u16 = 6;
const FINISHED: usize = 0x05b6;
const ENERGY: usize = 0x09c2;
const ENERGY_CAPACITY: usize = 0x09c4;
const DESTINATION: usize = 0xd914;
const LANDING_SITE: u16 = 0x22;
const CERES_START: u16 = 0x1f;
const SUBTITLES: usize = 0x09e2;

const PICTURES: [(ZebesPicture, usize, u16, &str); 7] = [
    (ZebesPicture::Planet, 30, 0x9558, "motion.Planet"),
    (
        ZebesPicture::Stars(StarField::First),
        28,
        0x975e,
        "motion.Stars(First)",
    ),
    (
        ZebesPicture::Stars(StarField::Second),
        26,
        0x979c,
        "motion.Stars(Second)",
    ),
    (
        ZebesPicture::Stars(StarField::Third),
        24,
        0x97bc,
        "motion.Stars(Third)",
    ),
    (
        ZebesPicture::Stars(StarField::Fourth),
        22,
        0x97d2,
        "motion.Stars(Fourth)",
    ),
    (ZebesPicture::English, 20, 0x9654, "motion.English"),
    (ZebesPicture::Japanese, 18, 0x968d, "motion.Japanese"),
];

pub(crate) fn starts(seed: &FrameRecord) -> Result<bool, Outcome> {
    Ok(word(seed, GAME_FLOW)? == SCENE_FLOW
        && word(seed, SCENE)? == 0xc699
        && byte(seed, 0x0051)? & 0x80 != 0)
}

pub(crate) fn content(rom: &std::path::Path) -> Result<data::assets::zebes::Zebes, Outcome> {
    Ok(super::cartridge::load(rom)?.scenes.zebes)
}

pub(crate) fn seed_state(
    rom: &std::path::Path,
    seed: &FrameRecord,
) -> Result<(game::State, data::assets::zebes::Zebes), Outcome> {
    if !starts(seed)? {
        return Err(data_failure(
            Some(seed.index),
            "blank station-to-Zebes landing context",
        ));
    }
    let destination = destination(word(seed, DESTINATION)?)
        .ok_or_else(|| data_failure(Some(seed.index), "flight loading context"))?;
    let content = content(rom)?;
    let palette = super::colour_effects::seed_palette(seed, "flight initial palette")?;
    let mut oam = Oam::default();
    let low = seed
        .oam
        .get(..512)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed low OAM"))?;
    for (out, &[x, y, tile, attributes]) in oam.low.iter_mut().zip(low.as_chunks::<4>().0) {
        *out = game::state::video::OamEntry {
            x,
            y,
            tile,
            attributes,
        };
    }
    let high = seed
        .oam
        .get(512..544)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed high OAM"))?;
    oam.high.copy_from_slice(high);
    let flight = State::start(
        SceneSeed {
            health: super::health_tail::decode(&seed.wram, Some(seed.index))?,
            colours: Colours {
                palette,
                effects: super::colour_effects::places(&seed.wram, &content)?,
            },
            oam,
            subtitles: if word(seed, SUBTITLES)? == 0 {
                SubtitleChoice::EnglishOnly
            } else {
                SubtitleChoice::WithJapanese
            },
        },
        destination,
    );
    let capacity = types::WholeEnergy::new(word(seed, ENERGY_CAPACITY)?)
        .ok_or_else(|| data_failure(Some(seed.index), "flight seed energy capacity"))?;
    let mut progress = session::progress::Progress::default();
    progress.inventory.supplies.energy_capacity = capacity;
    let display = crate::ppu::registers(&seed.ppu);
    let cgram = flight.colours.cgram();
    let video = game::exact::encode::dma::seeded(
        VideoMemory {
            vram: seed.vram.to_vec(),
            oam,
            cgram,
        },
        display,
        seed.ppu.dma.map(super::landing_site::channel),
        NmiBatch {
            registers: display,
            cgram,
            oam,
            ..NmiBatch::default()
        },
    );
    let world = game::State {
        mode: Some(game::ModeState::Escape(Box::new(Escape::Zebes(Box::new(
            flight,
        ))))),
        video: Some(Box::new(video).into()),
        frame_clock: Some(crate::replay::played::frame::seed(&seed.wram)?),
        progress: Some(progress),
        ..game::State::default()
    };
    Ok((world, content))
}

pub(crate) fn admit_seed(rom: &std::path::Path, seed: &FrameRecord) -> Result<Production, Outcome> {
    let (state, content) = seed_state(rom, seed)?;
    admit(state, content, seed.index)
}

fn admit(
    state: game::State,
    content: data::assets::zebes::Zebes,
    cut: u64,
) -> Result<Production, Outcome> {
    Production::admit_scene_state(
        state,
        SceneContent::Zebes(Box::new(content)),
        game::production::Rules::default(),
    )
    .map_err(|fault| {
        data_failure(
            Some(cut),
            &format!(
                "flight production admission {}",
                crate::replay::failure_text(&fault)
            ),
        )
    })
}

pub(crate) const fn cadence(record: &FrameRecord) -> Cut {
    if super::played::platform::finished(record) {
        Cut::Finished
    } else {
        Cut::BorrowedLag
    }
}

pub(crate) fn advance(
    production: &mut Production,
    input: Cut,
    cut: u64,
) -> Result<ProductionOutputs, Outcome> {
    match production.advance(SceneFrame::Zebes(input).into()) {
        Ok(output) if matches!(output.escape(), Some(EscapeOutput::Zebes(_))) => Ok(output),
        Err(ProductionFault::Unsupported(Unsupported::Zebes(fault))) => Err(Outcome::Unsupported {
            cut: Some(cut),
            dependency: format!("Zebes flight {}", crate::replay::failure_text(&fault)),
        }),
        _ => Err(data_failure(Some(cut), "flight production scope")),
    }
}

fn byte(record: &FrameRecord, index: usize) -> Result<u8, Outcome> {
    record
        .wram
        .get(index)
        .copied()
        .ok_or_else(|| data_failure(Some(record.index), "flight WRAM byte"))
}

fn word(record: &FrameRecord, index: usize) -> Result<u16, Outcome> {
    Ok(u16::from_le_bytes([
        byte(record, index)?,
        byte(record, index.saturating_add(1))?,
    ]))
}

fn quantity(field: &str, value: impl Into<i64>) -> Observation {
    Observation::quantity(format!("zebes.{field}"), value.into())
}

fn packed(field: &str, values: impl IntoIterator<Item = u16>) -> Observation {
    bytes(
        field,
        values.into_iter().flat_map(u16::to_le_bytes).collect(),
    )
}

fn bytes(field: &str, bytes: Vec<u8>) -> Observation {
    Observation {
        field: format!("zebes.{field}"),
        bytes,
    }
}

fn state(production: &Production) -> Result<(&State, types::WholeEnergy), Outcome> {
    let progress = production
        .world()
        .progress
        .as_ref()
        .ok_or_else(|| data_failure(None, "flight actual progress"))?;
    let capacity = progress.inventory.supplies.energy_capacity;
    if let Some(Escape::Zebes(state)) = production.escape() {
        Ok((state, capacity))
    } else if let Some(run) = production.departure()
        && let game::production::played::departure::Scene::Flight(state) = &run.scene
    {
        Ok((state, capacity))
    } else {
        Err(data_failure(None, "flight actual state"))
    }
}

pub(crate) fn actual(
    production: &Production,
    output: &Output,
) -> Result<Vec<Observation>, Outcome> {
    let (state, capacity) = state(production)?;
    let clock = production
        .world()
        .frame_clock
        .ok_or_else(|| data_failure(None, "flight actual clock"))?;
    let owned = &state.scene;
    let picture = &output.scene.picture;
    let (phase, counter, beat) = match owned.stage {
        ZebesStage::Pending => (0, 0, 0),
        ZebesStage::Revealing { fade, beat } => {
            (1, u16::from(fade == FadeCount::ONE), u16::from(beat.get()))
        }
        ZebesStage::Caption { age } => (2, age.0, 0),
        ZebesStage::Rightward => (3, 0, 0),
        ZebesStage::Banking => (4, 0, 0),
        ZebesStage::Leftward => (5, 0, 0),
        ZebesStage::Still { hold } => (6, hold.get(), 0),
        ZebesStage::Sliding => (7, 0, 0),
        ZebesStage::Leaving => (8, 0, 0),
        ZebesStage::Complete => (9, 0, 0),
    };
    let [x_whole, x_fraction] = fixed_words(owned.pose.scroll.x);
    let [y_whole, y_fraction] = fixed_words(owned.pose.scroll.y);
    let mut fields = Vec::from([
        quantity("stage", phase),
        quantity(
            "light",
            match picture.light {
                ScreenLight::Blank(_) => 0x80,
                ScreenLight::Lit(level) => level.get(),
            },
        ),
        quantity("mosaic", picture.mosaic.get()),
        quantity(
            "view",
            match picture.view {
                ZebesView::MosaicPage => 0,
                ZebesView::ShipAndSprites => 1,
                ZebesView::SpritesOnly => 2,
            },
        ),
        packed("counter", [counter, beat]),
        packed(
            "pose",
            [
                u16::from(owned.pose.angle.0),
                owned.pose.zoom.get(),
                x_whole,
                x_fraction,
                y_whole,
                y_fraction,
            ],
        ),
        packed(
            "scroll",
            [
                picture.plane.scroll.x.cast_unsigned(),
                picture.plane.scroll.y.cast_unsigned(),
            ],
        ),
        packed(
            "matrix",
            [
                picture.plane.matrix.a,
                picture.plane.matrix.b,
                picture.plane.matrix.c,
                picture.plane.matrix.d,
            ]
            .map(i16::cast_unsigned),
        ),
        quantity("energy", state.health.energy.whole.get()),
        quantity("maximum", capacity.get()),
        quantity("finished", clock.finished_frames),
        quantity("flow", flow_word(state.flow)),
        quantity("destination", destination_word(state.flow.destination())?),
    ]);
    for (which, _, _, field) in PICTURES {
        let at = owned.pictures[which].map(|motion| {
            let [x_whole, x_fraction] = fixed_words(motion.position.x);
            let [y_whole, y_fraction] = fixed_words(motion.position.y);
            [x_whole, x_fraction, y_whole, y_fraction, motion.speed.0]
        });
        fields.push(packed(field, at.into_iter().flatten()));
    }
    fields.extend(actual_outputs(production, state, output)?);
    Ok(fields)
}

fn actual_outputs(
    production: &Production,
    state: &State,
    output: &Output,
) -> Result<Vec<Observation>, Outcome> {
    let mut fields = Vec::new();
    let request = match (
        output.scene.requests.colour_effect,
        output.scene.requests.handoff.is_some(),
    ) {
        (Some(ColourEffectRequest::ReplaceActive { .. }), _) => 1,
        (Some(ColourEffectRequest::CaptionBrightens(_)), _) => 2,
        (Some(ColourEffectRequest::CaptionDims(_)), _) => 3,
        (None, true) => 4,
        (None, false) => 0,
    };
    fields.push(quantity("request", request));
    if output.scene.requests.pages.is_some() {
        let video = production
            .video()
            .ok_or_else(|| data_failure(None, "flight published video"))?;
        fields.extend(page_observations(&video.memory.vram)?);
        fields.push(packed(
            "palette.setup",
            state.colours.palette.0.iter().map(|colour| colour.bits()),
        ));
    }
    fields.push(packed(
        "palette",
        state.colours.palette.0.iter().map(|colour| colour.bits()),
    ));
    fields.push(bytes(
        "oam",
        oam_bytes(
            state
                .oam
                .low
                .iter()
                .map(|entry| [entry.x, entry.y, entry.tile, entry.attributes]),
            &state.oam.high,
        ),
    ));
    Ok(fields)
}

pub(crate) const fn flow_word(flow: Flow) -> u16 {
    match flow {
        Flow::Flight(_) => SCENE_FLOW,
        Flow::Loading(_) => LOADING_FLOW,
    }
}

pub(crate) const fn destination(word: u16) -> Option<NamedStart> {
    match word {
        LANDING_SITE => Some(NamedStart::LandingSite),
        CERES_START => Some(NamedStart::StationStart),
        _ => None,
    }
}

pub(crate) fn destination_word(destination: NamedStart) -> Result<u16, Outcome> {
    match destination {
        NamedStart::LandingSite => Ok(LANDING_SITE),
        NamedStart::StationStart => Ok(CERES_START),
        NamedStart::Elsewhere => Err(data_failure(None, "a destination without a word")),
    }
}

const fn fixed_words(position: Fixed) -> [u16; 2] {
    let [fraction_low, fraction_high, whole_low, whole_high] = position.0.to_le_bytes();
    [
        u16::from_le_bytes([whole_low, whole_high]),
        u16::from_le_bytes([fraction_low, fraction_high]),
    ]
}

fn oam_bytes(entries: impl IntoIterator<Item = [u8; 4]>, high: &[u8]) -> Vec<u8> {
    let mut visible = Vec::new();
    for (index, [x, y, tile, attributes]) in entries.into_iter().enumerate() {
        if y == game::exact::oam::HIDDEN_Y {
            continue;
        }
        let bits = match high.get(index / 4) {
            Some(&byte) => byte,
            None => 0,
        } >> (index % 4).wrapping_mul(2);
        visible.extend([
            u8::try_from(index).unwrap_or_default(),
            x,
            y,
            tile,
            attributes,
            bits & 3,
        ]);
    }
    visible
}

pub(crate) fn expected(
    previous: &FrameRecord,
    current: &FrameRecord,
) -> Result<ExpectedCut, Outcome> {
    let w = |at| word(current, at);
    let b = |at| byte(current, at);
    let flow = w(GAME_FLOW)?;
    let turn = if cadence(current) == Cut::BorrowedLag {
        FlightTurn::Held
    } else if word(previous, SCENE)? == 0xc699 {
        FlightTurn::Setup
    } else {
        FlightTurn::Advance
    };
    let stage = stage(current, flow)?;
    let raw_light = b(0x0051)?;
    let mut semantics = Vec::from([quantity(
        "light",
        if raw_light & 0x80 != 0 {
            0x80
        } else {
            raw_light & 15
        },
    )]);
    semantics.extend([
        quantity("energy", w(ENERGY)?),
        quantity("maximum", w(ENERGY_CAPACITY)?),
        quantity("finished", w(FINISHED)?),
        quantity("flow", w(GAME_FLOW)?),
        quantity("destination", w(DESTINATION)?),
    ]);
    if !matches!(turn, FlightTurn::Held) {
        semantics.extend(expected_picture(current, stage)?);
    }
    let outputs = expected_outputs(previous, current, turn)?;
    let semantic_count = semantics.len();
    let output_count = outputs.len();
    let fields = semantics.iter().chain(&outputs).cloned().collect();
    Ok(ExpectedCut {
        fields,
        semantics,
        semantic_count,
        output_count,
        replies: 0,
    })
}

fn stage(current: &FrameRecord, flow: u16) -> Result<i32, Outcome> {
    Ok(if flow == LOADING_FLOW {
        9
    } else {
        match word(current, SCENE)? {
            0xc699 => 0,
            0xc79c | 0xc7ca => 1,
            0xa38f => 2,
            0xc9f9 => 3,
            0xca36 => 4,
            0xca85 => 5,
            0xcad0 => 6,
            0xcade => 7,
            0xcadf => 8,
            _ => return Err(data_failure(Some(current.index), "flight observed stage")),
        }
    })
}

fn expected_picture(current: &FrameRecord, stage: i32) -> Result<Vec<Observation>, Outcome> {
    let w = |at| word(current, at);
    let b = |at| byte(current, at);
    let mut semantics = Vec::new();
    let caption_age = if stage == 2 {
        let end = match w(0x1b31)? {
            0xccbf => 64u16,
            0xccc5 => 96,
            0xcccb => 288,
            0xccd1 => 384,
            _ => {
                return Err(data_failure(
                    Some(current.index),
                    "flight observed caption hold",
                ));
            }
        };
        end.checked_sub(w(0x1b71)?)
            .ok_or_else(|| data_failure(Some(current.index), "flight observed caption age"))?
    } else {
        0
    };
    let counter = match stage {
        1 => [w(0x0725)?, w(0x1a51)? & 3],
        2 => [caption_age, 0],
        6 => [w(0x1a49)?, 0],
        _ => [0, 0],
    };
    semantics.extend([
        quantity("stage", stage),
        quantity("mosaic", (b(0x0057)? >> 4).saturating_add(1)),
        quantity(
            "view",
            if b(0x0055)? == 1 {
                0
            } else if b(0x0069)? == 17 {
                1
            } else {
                2
            },
        ),
        packed("counter", counter),
        packed(
            "pose",
            words_at(current, [0x198d, 0x198f, 0x1993, 0x1991, 0x1997, 0x1995])?,
        ),
        packed(
            "matrix",
            words_at(current, [0x0078, 0x007a, 0x007c, 0x007e])?,
        ),
        packed("scroll", words_at(current, [0x00b1, 0x00b3])?),
    ]);
    for (_, slot, picture, field) in PICTURES {
        let word = w(0x1a5dusize.saturating_add(slot))?;
        let at = match word {
            0 => None,
            _ if word == picture => Some(words_at(
                current,
                [0x1a7dusize, 0x1add, 0x1a9d, 0x1afd, 0x1b7d].map(|base| base.saturating_add(slot)),
            )?),
            _ => {
                return Err(data_failure(
                    Some(current.index),
                    "flight observed sprite picture",
                ));
            }
        };
        semantics.push(packed(field, at.into_iter().flatten()));
    }
    Ok(semantics)
}

#[derive(Clone, Copy)]
enum FlightTurn {
    Held,
    Setup,
    Advance,
}

fn expected_outputs(
    previous: &FrameRecord,
    current: &FrameRecord,
    turn: FlightTurn,
) -> Result<Vec<Observation>, Outcome> {
    let setup = matches!(turn, FlightTurn::Setup);
    let active = |name| has_effect(current, name);
    let incoming = |name| has_effect(previous, name);
    let request = if setup && active(0xe1a8)? && incoming(0xe1b8)? {
        1
    } else if active(0xe1b0)? && !incoming(0xe1b0)? {
        2
    } else if active(0xe1b4)? && !incoming(0xe1b4)? {
        3
    } else if word(current, GAME_FLOW)? == LOADING_FLOW
        && word(previous, GAME_FLOW)? != LOADING_FLOW
    {
        4
    } else {
        0
    };
    let mut outputs = Vec::from([quantity("request", request)]);
    if setup {
        outputs.extend(page_observations(&current.vram)?);
        outputs.push(packed("palette.setup", previous.cgram.iter().copied()));
    }
    if !matches!(turn, FlightTurn::Held) {
        let low = current
            .oam
            .get(..512)
            .ok_or_else(|| data_failure(Some(current.index), "flight record OAM"))?;
        let high = current
            .oam
            .get(512..544)
            .ok_or_else(|| data_failure(Some(current.index), "flight record high OAM"))?;
        outputs.push(bytes(
            "oam",
            oam_bytes(low.as_chunks::<4>().0.iter().copied(), high),
        ));
        outputs.push(packed("palette", current.cgram.iter().copied()));
    }
    Ok(outputs)
}

fn has_effect(record: &FrameRecord, id: u16) -> Result<bool, Outcome> {
    for address in (0x1e7d..0x1e8d).step_by(2) {
        if word(record, address)? == id {
            return Ok(true);
        }
    }
    Ok(false)
}

fn words_at<const N: usize>(record: &FrameRecord, at: [usize; N]) -> Result<Vec<u16>, Outcome> {
    at.into_iter().map(|index| word(record, index)).collect()
}

fn page_observations(vram: &[u16]) -> Result<[Observation; 4], Outcome> {
    let read = |range| {
        vram.get(range)
            .ok_or_else(|| data_failure(None, "flight drawing pages"))
    };
    Ok([
        bytes(
            "pages.ship",
            read(0..0x300)?
                .iter()
                .map(|&word| word.to_le_bytes()[0])
                .collect(),
        ),
        bytes(
            "pages.ship-tiles",
            read(0..0x4000)?
                .iter()
                .map(|&word| word.to_le_bytes()[1])
                .collect(),
        ),
        packed("pages.flat", read(0x5c00..0x6000)?.iter().copied()),
        packed("pages.tiles", read(0x6000..0x8000)?.iter().copied()),
    ])
}

pub(crate) fn play_cut(
    production: &mut Production,
    previous: &FrameRecord,
    current: &FrameRecord,
    cut: u64,
) -> Result<(), Outcome> {
    let output = advance(production, cadence(current), cut)?;
    let Some(EscapeOutput::Zebes(output)) = output.escape() else {
        return Err(data_failure(Some(cut), "flight production scope"));
    };
    super::compared(
        cut,
        &expected(previous, current)?.fields,
        &actual(production, output)?,
    )
}

#[cfg(test)]
pub(crate) fn assert_checkpoint_holds_the_admitted_picture(
    rom: &std::path::Path,
    seed: &FrameRecord,
) {
    let (state, mut changed) = seed_state(rom, seed).unwrap();
    let mut live = admit(state, changed.clone(), seed.index).unwrap();
    let finished = live
        .advance(SceneFrame::Zebes(Cut::Finished).into())
        .unwrap();
    let Some(EscapeOutput::Zebes(finished)) = finished.escape() else {
        panic!("Zebes publishes a finished picture");
    };

    let checkpoint = live.save().unwrap();
    let pivot_x = &mut changed.scene.pages.ship_origin.x;
    *pivot_x = pivot_x.wrapping_add(1);
    assert!(matches!(
        Production::restore(
            &checkpoint,
            game::production::Content {
                scene: Some(SceneContent::Zebes(Box::new(changed))),
                ..game::production::Content::default()
            },
            game::production::Rules::default(),
        ),
        Err(game::production::AdmissionFault::ContentChanged)
    ));
    let mut restored = live.restore_from(&checkpoint).unwrap();
    let held = restored
        .advance(SceneFrame::Zebes(Cut::BorrowedLag).into())
        .unwrap();
    let Some(EscapeOutput::Zebes(held)) = held.escape() else {
        panic!("Zebes returns its held picture");
    };
    let picture_held = held.scene.picture == finished.scene.picture;
    assert!(picture_held, "the lag cut holds its finished picture");
    assert_eq!(held.scene.requests, scenes::zebes::Requests::NONE);
    let state_held = restored.state() == live.state();
    assert!(state_held, "the lag cut holds its finished state");
}
