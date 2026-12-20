use super::{Frame, played};
use crate::replay::compare::Observation;
use crate::replay::ridley_warning_native as native;
use crate::replay::{data_failure, result::Outcome};
use actors::warning::state::{WarningPhase, WarningTypingProgress};
use game::exact::encode::tiles;
use game::production::played::warning_drawing::TextColours;
use session::progress::Progress;
use std::ops::Range;
use types::program::{At, Cursor, clip};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WarningPlane {
    Admitted,
    Unadmitted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Picture {
    colours: TextColours,
    footprint: Footprint,
    plane: WarningPlane,
    timer: data::assets::countdown::Figures,
}

impl Picture {
    pub(super) fn at_entry(
        origin: &super::Start<'_>,
        source: &crate::replay::ordinary::Content,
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
        Self::new(source, plane)
    }

    pub(super) fn new(
        source: &crate::replay::ordinary::Content,
        plane: WarningPlane,
    ) -> Result<Self, Outcome> {
        let footprint = Footprint::new(source.rom.lorom())
            .ok_or_else(|| data_failure(None, "Ceres warning footprint"))?;
        Ok(Self {
            colours: TextColours::default(),
            footprint,
            plane,
            timer: source.assets.looks.clock.clone(),
        })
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
        let state = room.station.actors.warning().ok_or_else(bad)?;
        let before = native::state(previous)?;
        let expected = native::state(current)?;
        self.footprint.check_writes(
            cut,
            (before.phase, expected.phase),
            outputs.station.warning.as_ref(),
        )?;
        let mut fields = Vec::from([
            phase(expected.phase),
            named("glow", i64::from(expected.glow)),
            named("stage", i64::from(expected.station)),
            named("main-boss", i64::from(expected.main_boss())),
            named(
                "defeat-offer",
                i64::from(!before.main_boss() && expected.main_boss()),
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
        let current = self.footprint.model_phase(state.phase)?;
        let mut fields = warning_activity(room, progress, (state, current), warning);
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
            self.art(current, &video.memory.vram)
                .ok_or_else(|| data_failure(None, "Ceres warning picture"))?,
        );
        Ok(fields)
    }

    fn art(&self, phase: native::Phase, vram: &[u16]) -> Option<[Observation; 2]> {
        let (sheets, text) = self.footprint.ranges(phase, self.plane);
        Some([
            art_words("ridley.warning.art", vram, sheets)?,
            art_words("ridley.warning.text", vram, &text)?,
        ])
    }

    pub(crate) fn held(
        &self,
        program: &actors::door::DoorProgram,
        (room, video, clock, progress): (
            &played::State,
            &played::room_video::RoomVideo,
            played::frame::State,
            &Progress,
        ),
    ) -> Result<Vec<Observation>, Outcome> {
        let state = room
            .station
            .actors
            .warning_for_turn()
            .ok_or_else(|| data_failure(None, "held warning state"))?;
        let mut fields = self.produced((room, &video.video, progress), state, None)?;
        fields.extend(super::ceres_doors::actual(&room.station, program)?);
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
    i64::from(request.delay.get())
}

fn warning_activity(
    room: &played::State,
    progress: &Progress,
    (state, current): (actors::warning::state::WarningState, native::Phase),
    warning: Option<&played::warning::Output>,
) -> Vec<Observation> {
    Vec::from([
        phase(current),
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
    ])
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

impl Footprint {
    fn model_phase(&self, phase: WarningPhase) -> Result<native::Phase, Outcome> {
        let bad = || data_failure(None, "Ceres warning progress");
        Ok(match phase {
            WarningPhase::WarningReady => native::Phase::Ready,
            WarningPhase::SettingArt(progress) => {
                native::Phase::Art(u16::try_from(progress.get()).map_err(|_| bad())?)
            }
            WarningPhase::Heading(left) => native::Phase::Heading(u16::from(left.get())),
            WarningPhase::Typing(WarningTypingProgress::Running(cursor)) => {
                self.typing(cursor).ok_or_else(bad)?
            }
            WarningPhase::EscapeReady => native::Phase::EscapeReady,
            WarningPhase::Escape => native::Phase::Escape,
            WarningPhase::Typing(WarningTypingProgress::EarlyEnd(_))
            | WarningPhase::SubtitleWait { .. } => return Err(bad()),
        })
    }

    fn typing(&self, cursor: Cursor) -> Option<native::Phase> {
        let count = match cursor.at {
            At::Before(_) if cursor == clip::START => 0,
            At::Before(_) => return None,
            At::On(index) => index.0.checked_add(1)?,
        };
        let printed = self
            .english
            .get(..count)?
            .iter()
            .filter(|cell| matches!(cell, native::TextCell::Letter(_)))
            .count();
        Some(native::Phase::Typing {
            consumed: u16::try_from(count).ok()?,
            wait: cursor.hold.get().checked_sub(1)?,
            audible: printed % 2 == 1,
        })
    }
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
    sheets: Vec<Range<usize>>,
    heading: Range<usize>,
    english: Vec<native::TextCell>,
}

impl Footprint {
    fn new(rom: import::rom::Lorom<'_>) -> Option<Self> {
        Some(Self {
            sheets: native::transfers(rom)?,
            heading: 0x50cb..0x50d4,
            english: native::text_cells(rom)?,
        })
    }

    fn loaded(&self, phase: native::Phase) -> usize {
        match phase {
            native::Phase::Ready => 0,
            native::Phase::Art(turn) => {
                let first_shared_transfer = 7;
                usize::from(turn).saturating_add(usize::from(turn >= first_shared_transfer))
            }
            native::Phase::Heading(_)
            | native::Phase::Typing { .. }
            | native::Phase::EscapeReady
            | native::Phase::Escape => self.sheets.len(),
        }
    }

    fn text_writes(&self, previous: native::Phase, current: native::Phase) -> Range<usize> {
        use native::{Phase, TextCell};
        match (previous, current) {
            (Phase::Art(_), Phase::Heading(_)) => self.heading.clone(),
            (
                Phase::Typing {
                    consumed: index, ..
                },
                Phase::Typing { consumed, .. },
            ) if consumed > index => match self.english.get(usize::from(index)) {
                Some(TextCell::Letter(at)) => *at..at.saturating_add(1),
                _ => 0..0,
            },
            _ => 0..0,
        }
    }

    fn check_writes(
        &self,
        cut: u64,
        (previous, current): (native::Phase, native::Phase),
        output: Option<&played::warning::Output>,
    ) -> Result<(), Outcome> {
        let expected = self
            .sheets
            .get(self.loaded(previous)..self.loaded(current))
            .ok_or_else(|| data_failure(Some(cut), "Ceres warning transfers"))?;
        let art = output
            .into_iter()
            .flat_map(|warning| &warning.art)
            .map(tiles::warning_sheet_span);
        if !art.eq(expected.iter().cloned().map(Some)) {
            return Err(Outcome::Difference {
                cut,
                field: "ridley.warning.art".into(),
            });
        }
        let text = output
            .into_iter()
            .flat_map(|warning| &warning.text)
            .map(|letter| {
                letter.glyph?;
                Some(tiles::warning_text_span(letter.place, 1)?.start)
            });
        if !text.eq(self.text_writes(previous, current).map(Some)) {
            return Err(Outcome::Difference {
                cut,
                field: "ridley.warning.text".into(),
            });
        }
        Ok(())
    }

    fn ranges(
        &self,
        phase: native::Phase,
        plane: WarningPlane,
    ) -> (&[Range<usize>], Vec<Range<usize>>) {
        let (heading, consumed) = match phase {
            native::Phase::Ready | native::Phase::Art(_) => (None, 0),
            native::Phase::Heading(_) => (Some(&self.heading), 0),
            native::Phase::Typing { consumed, .. } => (Some(&self.heading), usize::from(consumed)),
            native::Phase::EscapeReady | native::Phase::Escape => {
                (Some(&self.heading), self.english.len())
            }
        };
        let sheets = self.sheets.get(..self.loaded(phase)).unwrap_or_default();
        let text = heading
            .cloned()
            .into_iter()
            .chain(
                self.english
                    .iter()
                    .take(consumed)
                    .filter_map(|cell| match cell {
                        native::TextCell::Blank(_) if plane == WarningPlane::Unadmitted => None,
                        native::TextCell::Letter(position) | native::TextCell::Blank(position) => {
                            Some(*position..position.saturating_add(1))
                        }
                    }),
            )
            .collect();
        (sheets, text)
    }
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
