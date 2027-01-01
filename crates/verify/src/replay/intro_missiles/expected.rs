use super::{
    data_failure,
    observe::{
        Arming, Body, CLOCK, EXHAUST, Exhaust, ExhaustPicture, OAM, OamPiece, SLOTS, Shot,
        WeaponState, expected_events, field, pieces, stock,
    },
    word,
};
use crate::replay::{
    compare::Observation, played::platform::is_finished, readers::ExpectedCut, result::Outcome,
};
use data::spritemap::Spritemap;
use import::rom::{Lorom, RomAddress};
use oracle_record::FrameRecord;
use types::{Pair, bounded::add_words};

const FLIGHT: u16 = 0x9f03;
const IMPACT: u16 = 0xa039;
const EXHAUST_START: u16 = 0xb5a1;
const SPRITES: u8 = 0x93;

#[derive(Clone)]
struct ShotPicture {
    pointer: u16,
    map: Spritemap,
}

#[derive(Clone)]
pub(crate) struct Expected {
    shot_pictures: Vec<ShotPicture>,
    puff_pictures: Vec<u16>,
    missile_oam_attributes: Vec<u16>,
}

impl Expected {
    pub(crate) fn load(rom: Lorom<'_>) -> Result<Self, Outcome> {
        let flight = rom_word(rom, SPRITES, add_words(FLIGHT, 2).value.get())?;
        let shot_pictures = shot_pictures(rom, flight)?;
        let puff_pictures = (0..4_u16)
            .map(|frame| puff_picture(rom, frame))
            .collect::<Result<Vec<u16>, Outcome>>()?;
        let pieces = rom_word(rom, SPRITES, flight)?;
        let missile_oam_attributes = puff_pictures
            .iter()
            .copied()
            .map(Ok)
            .chain((0..pieces).map(|piece| piece_attributes(rom, flight, piece)))
            .collect::<Result<Vec<u16>, Outcome>>()?;
        Ok(Self {
            shot_pictures,
            puff_pictures,
            missile_oam_attributes,
        })
    }

    pub(crate) fn played(
        &self,
        frame: &FrameRecord,
        weapons: WeaponState<'_>,
        draws: Option<&[Vec<render::sprite::SpriteDrawRequest>; 2]>,
    ) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
        let mut expected = self.state(frame)?;
        let mut actual = super::observe::weapon_state(weapons)?;
        if let Some(observed) = draws {
            actual.push(Observation::encoded(OAM, &drawn_sprites(observed)?)?);
            expected.push(Observation::encoded(OAM, &self.oam(frame)?)?);
        }
        Ok(crate::replay::compare::ObservationLanes { expected, actual })
    }

    pub(crate) fn made(
        &self,
        frame: &FrameRecord,
        shots: &projectiles::State,
    ) -> Result<crate::replay::compare::ObservationLanes<Vec<Observation>>, Outcome> {
        Ok(crate::replay::compare::ObservationLanes {
            expected: self.shots(frame)?,
            actual: super::observe::shots(shots)?.into(),
        })
    }

    pub(crate) fn read(
        &self,
        prior: Option<&FrameRecord>,
        frame: &FrameRecord,
    ) -> Result<ExpectedCut, Outcome> {
        let semantics = self.state(frame)?;
        let mut fields = semantics.clone();
        fields.extend(expected_events(
            prior.map(|f| f.wram.as_ref()),
            &frame.wram,
            frame.index,
        )?);
        let sprites = if is_finished(frame) {
            self.oam(frame)?
        } else {
            Vec::new()
        };
        fields.push(Observation::encoded(OAM, &sprites)?);
        Ok(ExpectedCut {
            semantic_count: semantics.len(),
            output_count: fields.len().saturating_sub(semantics.len()),
            replies: 0,
            fields,
            semantics,
        })
    }

    fn state(
        &self,
        frame: &FrameRecord,
    ) -> Result<Vec<crate::replay::compare::Observation>, Outcome> {
        let w = |at| word(frame, at);
        let count = w(0x09c6)?;
        let arming = match (w(0x09d2)?, w(0x0a04)?) {
            (1, 0) => Arming::Missile,
            (1, _) => Arming::OneShotMissile,
            (_, 0) => Arming::NoMissile,
            (_, _) => Arming::OneShotOther,
        };
        let stock = stock(count, arming, w(0x18ac)?)?;
        Ok(core::iter::once(stock).chain(self.shots(frame)?).collect())
    }

    fn shots(
        &self,
        frame: &FrameRecord,
    ) -> Result<Vec<crate::replay::compare::Observation>, Outcome> {
        let w = |at| word(frame, at);
        let slots = (0..10_usize)
            .step_by(2)
            .map(|offset| self.slot(frame, offset))
            .collect::<Result<Vec<Shot>, Outcome>>()?;
        let exhaust = (0..36_usize)
            .step_by(2)
            .map(|offset| self.puff(frame, offset))
            .collect::<Result<Vec<Exhaust>, Outcome>>()?;
        Ok(Vec::from([
            field(CLOCK, &[w(0x0ccc)?, w(0x0cce)?]),
            Observation::encoded(SLOTS, &slots)?,
            Observation::encoded(EXHAUST, &exhaust)?,
        ]))
    }

    fn slot(&self, frame: &FrameRecord, offset: usize) -> Result<Shot, Outcome> {
        let w = |column: usize| word(frame, column.saturating_add(offset));
        let trail_timer = w(0x0c90)?;
        let position_fraction = Pair {
            x: w(0x0b8c)?,
            y: w(0x0ba0)?,
        };
        match w(0x0c40)? {
            0 => Ok(Shot::Free {
                trail_timer,
                position_fraction,
            }),
            at => self.occupied(frame, offset, at),
        }
    }

    fn occupied(&self, frame: &FrameRecord, offset: usize, at: u16) -> Result<Shot, Outcome> {
        let w = |column: usize| word(frame, column.saturating_add(offset));
        let bad = || data_failure(Some(frame.index), "cinematic missile body record");
        let base = match w(0x0c18)? {
            0x8100 => Ok(FLIGHT),
            0x8800 => Ok(IMPACT),
            _ => Err(bad()),
        }?;
        let cursor = at
            .checked_sub(base)
            .filter(|distance| distance.is_multiple_of(8))
            .ok_or_else(bad)?
            / 8;
        let pointer = w(0x0cb8)?;
        let art = self
            .shot_pictures
            .iter()
            .position(|picture| picture.pointer == pointer)
            .and_then(|index| u16::try_from(index).ok())
            .ok_or_else(bad)?;
        if w(0x0c04)? != 7 || w(0x0c7c)? != 0x0100 {
            Err(bad())
        } else {
            let body = body(frame, offset, cursor, art)?;
            Ok(match base {
                FLIGHT => Shot::Flying {
                    body,
                    consumed: projectiles::ShotConsumption::Available,
                },
                _ => Shot::Impact(body),
            })
        }
    }

    fn puff(&self, frame: &FrameRecord, offset: usize) -> Result<Exhaust, Outcome> {
        let w = |column: usize| word(frame, column.saturating_add(offset));
        let hold = w(0xd658)?;
        match (w(0xd67c)?, hold) {
            (0, 0) => Ok(Exhaust::Free),
            (0, _) => self.drifting(frame, offset, hold),
            _ => Err(data_failure(Some(frame.index), "cinematic exhaust record")),
        }
    }

    fn drifting(&self, frame: &FrameRecord, offset: usize, hold: u16) -> Result<Exhaust, Outcome> {
        let w = |column: usize| word(frame, column.saturating_add(offset));
        let bad = || data_failure(Some(frame.index), "cinematic exhaust record");
        let x = w(0xd730)?;
        let y = w(0xd778)?;
        let art = slot_index(&self.puff_pictures, w(0xd6e8)?).ok_or_else(bad)?;
        let next = add_words(art, 1).value.get();
        if w(0xd754)? != x
            || w(0xd79c)? != y
            || w(0xd6a0)? != add_words(EXHAUST_START, next.wrapping_mul(4)).value.get()
        {
            Err(bad())
        } else {
            Ok(Exhaust::Puff {
                position: Pair { x, y },
                next_frame: next,
                remaining_hold: hold,
                picture: Some(art),
            })
        }
    }

    fn oam(&self, frame: &FrameRecord) -> Result<Vec<OamPiece>, Outcome> {
        let (low, high) = frame
            .oam
            .split_at_checked(512)
            .ok_or_else(|| data_failure(Some(frame.index), "cinematic missile OAM"))?;
        let visible = pieces(low.as_chunks::<4>().0, high);
        self.check_impact_omission(frame, &visible)?;
        Ok(visible
            .into_iter()
            .filter(|piece| self.missile_oam_attributes.contains(&piece.attributes))
            .collect())
    }

    fn check_impact_omission(
        &self,
        frame: &FrameRecord,
        visible: &[OamPiece],
    ) -> Result<(), Outcome> {
        let camera = [word(frame, 0x0911)?, word(frame, 0x0915)?];
        for offset in (0..10_usize).step_by(2) {
            self.require_omitted_impact(frame, visible, ImpactPosition { offset, camera })?;
        }
        Ok(())
    }

    fn require_omitted_impact(
        &self,
        frame: &FrameRecord,
        visible: &[OamPiece],
        ImpactPosition { offset, camera }: ImpactPosition,
    ) -> Result<(), Outcome> {
        match word(frame, 0x0c18_usize.saturating_add(offset))? {
            0x8800 => self.omitted_impact(frame, visible, ImpactPosition { offset, camera }),
            _ => Ok(()),
        }
    }

    fn omitted_impact(
        &self,
        frame: &FrameRecord,
        visible: &[OamPiece],
        ImpactPosition { offset, camera }: ImpactPosition,
    ) -> Result<(), Outcome> {
        let w = |column: usize| word(frame, column.saturating_add(offset));
        let picture = w(0x0cb8)?;
        let map = &self
            .shot_pictures
            .iter()
            .find(|entry| entry.pointer == picture)
            .ok_or_else(|| data_failure(Some(frame.index), "live missile impact picture"))?
            .map;
        let [camera_x, camera_y] = camera;
        let x = w(0x0b64)?.wrapping_sub(camera_x);
        let y = w(0x0b78)?.wrapping_sub(camera_y);
        if has_impact_piece(visible, map, x, y) {
            Err(data_failure(
                Some(frame.index),
                "cinematic impact appears in OAM",
            ))
        } else {
            Ok(())
        }
    }
}

fn body(frame: &FrameRecord, offset: usize, cursor: u16, art: u16) -> Result<Body, Outcome> {
    let w = |column: usize| word(frame, column.saturating_add(offset));
    Ok(Body {
        trail_timer: w(0x0c90)?,
        position_fraction: Pair {
            x: w(0x0b8c)?,
            y: w(0x0ba0)?,
        },
        position_integer: Pair {
            x: w(0x0b64)?,
            y: w(0x0b78)?,
        },
        speed: Pair {
            x: w(0x0bdc)?,
            y: w(0x0bf0)?,
        },
        heading: Pair { x: u16::MAX, y: 0 },
        radius: Pair {
            x: w(0x0bb4)?,
            y: w(0x0bc8)?,
        },
        damage: w(0x0c2c)?,
        remaining_hold: w(0x0c54)?,
        next_frame: cursor,
        picture: Some(art),
        kind: projectiles::ShotKind::Missile(projectiles::MissileLaunch::Launched),
        exhaust_picture: ExhaustPicture::Assigned,
    })
}

#[derive(Clone, Copy)]
struct ImpactPosition {
    offset: usize,
    camera: [u16; 2],
}

fn has_impact_piece(visible: &[OamPiece], map: &Spritemap, x: u16, y: u16) -> bool {
    map.entries
        .iter()
        .any(|piece| visible.contains(&placed_piece(piece, x, y)))
}

fn placed_piece(piece: &data::spritemap::SpritemapEntry, x: u16, y: u16) -> OamPiece {
    OamPiece {
        x: add_words(x, piece.x.cast_unsigned()).value.get() & 511,
        y: add_words(y, u16::from(piece.y)).value.get() & 255,
        attributes: piece.attributes.word(),
        size: piece.size,
    }
}

fn drawn_sprites(
    draws: &[Vec<render::sprite::SpriteDrawRequest>; 2],
) -> Result<Vec<OamPiece>, Outcome> {
    let oam = game::production::played::intro_missiles::prepare_sprite_visits(
        draws,
        render::budget::Rules::REFERENCE,
    )
    .map_err(|refusal| crate::replay::sprite_refusal(None, refusal))?;
    Ok(super::observe::actual_oam(&oam))
}

fn puff_picture(rom: Lorom<'_>, frame: u16) -> Result<u16, Outcome> {
    rom_word(
        rom,
        0x90,
        add_words(
            add_words(EXHAUST_START, frame.wrapping_mul(4)).value.get(),
            2,
        )
        .value
        .get(),
    )
}

fn piece_attributes(rom: Lorom<'_>, flight: u16, piece: u16) -> Result<u16, Outcome> {
    rom_word(
        rom,
        SPRITES,
        add_words(add_words(flight, piece.wrapping_mul(5)).value.get(), 5)
            .value
            .get(),
    )
}

fn shot_pictures(rom: Lorom<'_>, flight: u16) -> Result<Vec<ShotPicture>, Outcome> {
    let pointers = std::iter::once(Ok(flight))
        .chain((0..6_u16).map(|number| impact_picture(rom, number)))
        .collect::<Result<Vec<u16>, Outcome>>()?;
    pointers
        .iter()
        .enumerate()
        .filter(|&(index, &pointer)| is_first_seen(&pointers, index, pointer))
        .map(|(_, &pointer)| shot_picture(rom, pointer))
        .collect()
}

fn is_first_seen(pointers: &[u16], index: usize, pointer: u16) -> bool {
    pointers.iter().position(|&other| other == pointer) == Some(index)
}

fn impact_picture(rom: Lorom<'_>, number: u16) -> Result<u16, Outcome> {
    let address = add_words(add_words(IMPACT, number.wrapping_mul(8)).value.get(), 2)
        .value
        .get();
    rom_word(rom, SPRITES, address)
}

fn shot_picture(rom: Lorom<'_>, pointer: u16) -> Result<ShotPicture, Outcome> {
    let map = import::spritemap::load(rom, RomAddress::new(SPRITES, pointer))
        .map_err(|_| data_failure(None, "independent impact picture source"))?;
    Ok(ShotPicture { pointer, map })
}

fn slot_index(values: &[u16], value: u16) -> Option<u16> {
    values
        .iter()
        .position(|&existing| existing == value)
        .and_then(|index| u16::try_from(index).ok())
}

fn missing_picture_source() -> Outcome {
    data_failure(None, "independent missile picture source")
}

fn rom_word(rom: Lorom<'_>, bank: u8, address: u16) -> Result<u16, Outcome> {
    let bytes = rom
        .read(RomAddress::new(bank, address), 2)
        .map_err(|_| missing_picture_source())?;
    Ok(u16::from_le_bytes(
        bytes
            .first_chunk::<2>()
            .ok_or_else(missing_picture_source)
            .copied()?,
    ))
}
