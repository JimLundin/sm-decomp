use super::{Frame, played};
use crate::replay::compare::Observation;
use crate::replay::ridley_warning_native as native;
use crate::replay::{data_failure, result::Outcome};
use actors::warning::state::{StrokeBeat, TypingWait, WarningPhase};
use data::assets::ridley_warning::{Art, Place};
use game::production::played::warning_drawing::TextColours;
use session::progress::Progress;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WarningPlane {
    Admitted,
    Unadmitted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    colours: TextColours,
    footprint: Option<Footprint>,
    plane: WarningPlane,
    timer: data::assets::countdown::Figures,
}

impl Picture {
    pub(super) fn at_entry(
        origin: &super::Start<'_>,
        assets: &data::assets::Content,
        video: &mut played::room_video::RoomVideo,
    ) -> Result<Self, Outcome> {
        let plane = match origin {
            super::Start::Room(seed) if native::is_warning_room(seed) => {
                video.video.memory.vram = super::warning_vram(seed)?;
                WarningPlane::Admitted
            }
            super::Start::Room(_) | super::Start::Fight(_) | super::Start::Preparing(..) => {
                WarningPlane::Unadmitted
            }
        };
        Ok(Self::new(
            assets.looks.clock.clone(),
            Some(&assets.ceres.warning),
            plane,
        ))
    }

    pub(crate) fn new(
        timer: data::assets::countdown::Figures,
        art: Option<&Art>,
        plane: WarningPlane,
    ) -> Self {
        let footprint = art.and_then(Footprint::new);
        Self {
            colours: TextColours::default(),
            footprint,
            plane,
            timer,
        }
    }

    pub(crate) fn checked(
        &mut self,
        frame: &Frame<'_>,
        (room, video, progress): (&played::State, &game::state::video::Video, &Progress),
        outputs: &played::Outputs,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let Frame {
            previous,
            current,
            cut,
            ..
        } = *frame;
        let bad = || data_failure(Some(cut), "Ceres warning picture");
        let state = room.station.warning.ok_or_else(bad)?;
        let expected = native::state(current)?;
        let mut fields = Vec::from([
            phase(expected.phase),
            named("glow", i64::from(expected.glow)),
            named("stage", i64::from(expected.station)),
            named("main-boss", i64::from(expected.main_boss())),
            named(
                "defeat-offer",
                i64::from(!native::state(previous)?.main_boss() && expected.main_boss()),
            ),
            named("music", native_music(native::music(previous, current)?)),
            named("stroke", i64::from(native::strokes(previous, current)?)),
        ]);
        self.colours
            .advance(&room.palette, frame.passing.timing)
            .map_err(|_| bad())?;
        for (field, slots) in [("english", 81..84), ("heading", 97..100)] {
            fields.push(words(
                format!("ridley.warning.{field}.live"),
                read_live_colours(current, slots.clone()).ok_or_else(bad)?,
            ));
            let published = current.cgram.get(slots).ok_or_else(bad)?;
            fields.push(words(
                format!("ridley.warning.{field}.published"),
                published.iter().copied(),
            ));
        }
        fields.extend(self.art(expected.phase, &current.vram).ok_or_else(bad)?);
        let actual = self.produced(
            (room, video, progress),
            state,
            outputs.station.warning.as_ref(),
        )?;
        Ok((fields, actual))
    }

    fn produced(
        &self,
        (room, video, progress): (&played::State, &game::state::video::Video, &Progress),
        state: actors::warning::state::WarningState,
        warning: Option<&played::warning::Output>,
    ) -> Result<Vec<Observation>, Outcome> {
        let mut fields = warning_activity(room, progress, state, warning)?;
        let (live, published) = self.colours.values();
        for (field, (live, published)) in ["english", "heading"]
            .into_iter()
            .zip(live.into_iter().zip(published))
        {
            fields.push(words(
                format!("ridley.warning.{field}.live"),
                live.map(render::Colour::bits),
            ));
            fields.push(words(
                format!("ridley.warning.{field}.published"),
                published.map(render::Colour::bits),
            ));
        }
        fields.extend(
            self.art(model_phase(state.phase)?, &video.memory.vram)
                .ok_or_else(|| data_failure(None, "Ceres warning picture"))?,
        );
        Ok(fields)
    }

    fn art(&self, phase: native::Phase, vram: &[u16]) -> Option<[Observation; 2]> {
        let (sheets, text) = self.footprint.as_ref()?.ranges(phase, self.plane);
        Some([
            art_words("ridley.warning.art", vram, &sheets)?,
            art_words("ridley.warning.text", vram, &text)?,
        ])
    }

    pub(crate) fn held(
        &self,
        (room, video, clock, progress): (
            &played::State,
            &played::room_video::RoomVideo,
            played::frame::State,
            &Progress,
        ),
    ) -> Result<Vec<Observation>, Outcome> {
        let state = admitted_state(&room.station)
            .ok_or_else(|| data_failure(None, "held warning state"))?;
        let mut fields = self.produced((room, &video.video, progress), state, None)?;
        fields.extend(super::ceres_doors::actual(&room.station));
        fields.extend(super::quake::actual(room, None));
        fields.extend(super::frame::actual(clock));
        fields.extend(super::hud::countdown(room.hud.countdown));
        fields.push(super::hud::expiry_actual(hud::CountdownExpiry::NoExpiry));
        if let hud::Countdown::Begun(clock) = room.hud.countdown {
            fields.extend(held_clock(&self.timer, &video.clock_picture, clock)?);
        }
        Ok(fields)
    }

    pub(crate) fn clock(
        &self,
        frame: &Frame<'_>,
        picture: &played::clock_picture::ClockPicture,
    ) -> Result<(Vec<Observation>, Vec<Observation>), Outcome> {
        let Frame { current, cut, .. } = *frame;
        let bad = || data_failure(Some(cut), "Ceres countdown drawing");
        let (mut fields, mut actual) = (Vec::new(), Vec::new());
        let hud::Countdown::Begun(clock) = crate::replay::hud::countdown_origin(&current.wram)?
        else {
            return Ok((fields, actual));
        };
        let (batch, pieces_drawn) =
            crate::replay::hud::countdown_drawn(&self.timer, clock).ok_or_else(bad)?;
        let shadow = native::contains_sprite_draw(
            current.wram.get(native::SHADOW_OAM).ok_or_else(bad)?,
            &batch,
            pieces_drawn,
        );
        let published = native::contains_sprite_draw(&current.oam, &batch, pieces_drawn);
        for (field, present, image, actual_pieces) in [
            (
                "clock.shadow",
                shadow,
                current.wram.get(native::SHADOW_OAM).ok_or_else(bad)?,
                &picture.prepared,
            ),
            (
                "clock.published",
                published,
                &current.oam,
                &picture.published,
            ),
        ] {
            fields.push(named(field, i64::from(present)));
            let value = clock_pieces(image, actual_pieces, pieces_drawn);
            actual.push(named(field, value));
        }
        Ok((fields, actual))
    }
}

fn held_clock(
    timer: &data::assets::countdown::Figures,
    picture: &played::clock_picture::ClockPicture,
    clock: hud::BegunCountdown,
) -> Result<Vec<Observation>, Outcome> {
    let (batch, pieces_drawn) = crate::replay::hud::countdown_drawn(timer, clock)
        .ok_or_else(|| data_failure(None, "held countdown drawing"))?;
    let expected = crate::replay::blackout::observe::oam_bytes(&batch.oam);
    Ok([
        ("clock.shadow", &picture.prepared),
        ("clock.published", &picture.published),
    ]
    .into_iter()
    .map(|(field, pieces)| {
        named(
            field,
            i64::from(
                !pieces.is_empty()
                    && pieces.len() == pieces_drawn
                    && contains_clock(&expected, pieces),
            ),
        )
    })
    .collect())
}

const fn admitted_state(
    station: &played::station::State,
) -> Option<actors::warning::state::WarningState> {
    if let Some(state) = station.warning {
        return Some(state);
    }
    if station.ridley_warning_ready() {
        return Some(actors::warning::state::WarningState::ready());
    }
    None
}

fn native_music(music: Option<u16>) -> i64 {
    let Some(number) = music else {
        return -1;
    };
    i64::from(number)
}

fn optional_music(warning: Option<&played::warning::Output>) -> i64 {
    let Some(request) = warning.and_then(|warning| warning.music.as_ref()) else {
        return -1;
    };
    i64::from(request.delay.passes().get())
}

fn warning_activity(
    room: &played::State,
    progress: &Progress,
    state: actors::warning::state::WarningState,
    warning: Option<&played::warning::Output>,
) -> Result<Vec<Observation>, Outcome> {
    Ok(Vec::from([
        phase(model_phase(state.phase)?),
        named("glow", i64::from(state.glow.get())),
        named(
            "stage",
            match room.station.stage {
                actors::population::stage::Stage::Calm => 0,
                actors::population::stage::Stage::Getaway => 1,
                actors::population::stage::Stage::Escape => 2,
            },
        ),
        named(
            "main-boss",
            i64::from(progress.defeated[types::Area::Ceres][types::BossKind::MainBoss]),
        ),
        named(
            "defeat-offer",
            i64::from(
                warning
                    .and_then(played::warning::Output::progress_report)
                    .is_some(),
            ),
        ),
        named("music", optional_music(warning)),
        named(
            "stroke",
            i64::from(matches!(warning, Some(warning) if warning.stroke.is_some())),
        ),
    ]))
}

fn clock_pieces(image: &[u8], pieces: &[[u8; 5]], count: usize) -> i64 {
    if pieces.is_empty() {
        return 0;
    }
    if pieces.len() == count && contains_clock(image, pieces) {
        return 1;
    }
    -1
}

fn contains_clock(image: &[u8], pieces: &[[u8; 5]]) -> bool {
    let Some((low, high)) = image.split_at_checked(game::state::video::OAM_SPRITES * 4) else {
        return false;
    };
    low.as_chunks::<4>()
        .0
        .windows(pieces.len())
        .enumerate()
        .any(|(start, window)| {
            window
                .iter()
                .zip(pieces)
                .enumerate()
                .all(|(offset, (raw, piece))| {
                    let at = start.saturating_add(offset);
                    raw == &piece[..4] && packed_high_matches(high, at, piece[4])
                })
        })
}

fn packed_high_matches(high: &[u8], at: usize, expected: u8) -> bool {
    matches!(high.get(at / 4), Some(byte) if (byte >> ((at % 4).wrapping_mul(2))) & 3 == expected)
}

fn phase(phase: native::Phase) -> Observation {
    let parts = match phase {
        native::Phase::Ready => [0_u16, 0, 0, 0],
        native::Phase::Art(progress) => [1, progress, 0, 0],
        native::Phase::Heading(left) => [2, left, 0, 0],
        native::Phase::Typing {
            consumed,
            wait,
            audible,
        } => [3, consumed, wait, u16::from(audible)],
        native::Phase::EscapeReady => [4, 0, 0, 0],
        native::Phase::Escape => [5, 0, 0, 0],
    };
    words("ridley.warning.phase", parts)
}

fn model_phase(phase: WarningPhase) -> Result<native::Phase, Outcome> {
    let bad = || data_failure(None, "Ceres warning progress");
    Ok(match phase {
        WarningPhase::WarningReady => native::Phase::Ready,
        WarningPhase::SettingArt(progress) => {
            native::Phase::Art(u16::try_from(progress.get()).map_err(|_| bad())?)
        }
        WarningPhase::Heading(left) => native::Phase::Heading(u16::from(left.get())),
        WarningPhase::Typing(typing) => native::Phase::Typing {
            consumed: u16::try_from(typing.consumed).map_err(|_| bad())?,
            wait: match typing.wait {
                TypingWait::Ready => 0,
                TypingWait::OneRun => 1,
                TypingWait::TwoRuns => 2,
            },
            audible: typing.beat == StrokeBeat::Audible,
        },
        WarningPhase::EscapeReady => native::Phase::EscapeReady,
        WarningPhase::Escape => native::Phase::Escape,
        WarningPhase::SubtitleWait { .. } => return Err(bad()),
    })
}

fn named(field: &str, value: i64) -> Observation {
    Observation::quantity(format!("ridley.warning.{field}"), value)
}

fn words(field: impl Into<String>, values: impl IntoIterator<Item = u16>) -> Observation {
    Observation {
        field: field.into(),
        bytes: values.into_iter().flat_map(u16::to_le_bytes).collect(),
    }
}

fn read_live_colours(
    record: &oracle_record::FrameRecord,
    slots: std::ops::Range<usize>,
) -> Option<impl Iterator<Item = u16>> {
    let start = 0xc000_usize.checked_add(slots.start.checked_mul(2)?)?;
    let end = 0xc000_usize.checked_add(slots.end.checked_mul(2)?)?;
    Some(
        record
            .wram
            .get(start..end)?
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(u16::from_le_bytes),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Footprint {
    sprites: Vec<Range<usize>>,
    foreground: Vec<Range<usize>>,
    heading: Range<usize>,
    english: Vec<(Range<usize>, bool)>,
}

impl Footprint {
    fn new(art: &Art) -> Option<Self> {
        let patch = |patch: &data::assets::ridley_warning::SheetPatch| {
            let start =
                0x6000_usize.checked_add(usize::from(patch.first.0).checked_mul(16)?)? % 32768;
            Some(start..start.checked_add(patch.tiles.0.len().checked_mul(16)?)?)
        };
        let english = art
            .english
            .iter()
            .map(|letter| Some((map(letter.place, 1)?, letter.glyph.is_some())))
            .collect::<Option<_>>()?;
        Some(Self {
            sprites: art.sprites.iter().map(patch).collect::<Option<_>>()?,
            foreground: art
                .foreground
                .iter()
                .map(|value| patch(&value.patch))
                .collect::<Option<_>>()?,
            heading: map(art.heading.first, art.heading.cells.len())?,
            english,
        })
    }

    fn ranges(
        &self,
        phase: native::Phase,
        plane: WarningPlane,
    ) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
        let (loaded, heading, consumed) = match phase {
            native::Phase::Ready => (0, None, 0),
            native::Phase::Art(loaded) => (usize::from(loaded), None, 0),
            native::Phase::Heading(_) => (14, Some(&self.heading), 0),
            native::Phase::Typing { consumed, .. } => {
                (14, Some(&self.heading), usize::from(consumed))
            }
            native::Phase::EscapeReady | native::Phase::Escape => {
                (14, Some(&self.heading), self.english.len())
            }
        };
        let sheets = self
            .sprites
            .iter()
            .take(loaded)
            .chain(self.foreground.iter().take(loaded.saturating_sub(6)))
            .cloned()
            .collect();
        let text = heading
            .cloned()
            .into_iter()
            .chain(
                self.english
                    .iter()
                    .take(consumed)
                    .filter(|(_, glyph)| plane == WarningPlane::Admitted || *glyph)
                    .map(|(range, _)| range.clone()),
            )
            .collect();
        (sheets, text)
    }
}

fn map(place: Place, columns: usize) -> Option<Range<usize>> {
    let start = 0x5000_usize
        .checked_add(usize::from(place.row).checked_mul(32)?)?
        .checked_add(usize::from(place.column))?;
    Some(start..start.checked_add(columns)?)
}

fn art_words(field: &str, vram: &[u16], spans: &[Range<usize>]) -> Option<Observation> {
    let mut bytes = Vec::new();
    for span in spans {
        bytes.extend(
            vram.get(span.clone())?
                .iter()
                .flat_map(|word| word.to_le_bytes()),
        );
    }
    Some(Observation {
        field: field.into(),
        bytes,
    })
}
