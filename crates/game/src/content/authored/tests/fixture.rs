use super::super::{MovementInputs, Rules, Run};
use core::num::{NonZeroU8, Wrapping};
use data::assets::art::{RowColours, Tile, TileSheet};
use data::assets::audio::{Envelope, Instrument, SampleId, SampleSource};
use data::assets::authored::{Art, Cell, Frame, Room, Show, Sounds};
use player::movement::{Choices, ElevatorMotion, MovementCinematic, Phase, Samus};
use render::piece::PieceOffset;
use render::sprite::{
    SpriteFigure, SpriteLook, SpritePicture, SpritePiece, SpritePriority, SpriteSize,
};
use render::{Colour, SpriteSet};
use sha2::{Digest, Sha256};
use sound::frame::{EffectCadence, FrameCadence, TurnCount};
use sound::{CueId, EffectOffer, MusicEvent, MusicTurns, MusicalPitch, TimbreId};
use types::program::Frames;
use types::room_cell::DoorPlace;
use types::{Pair, px};

pub(super) const GOLD: Colour = Colour::from_channels([27, 19, 3]);
pub(super) const GREEN: Colour = Colour::from_channels([2, 29, 9]);
const BELL: TimbreId = TimbreId(0);

pub(super) fn room(ink: u8) -> Room {
    let cells = (0..160).map(|number| match number {
        127 => Cell::Door(DoorPlace(3)),
        128.. => Cell::Solid,
        _ => Cell::Air,
    });
    Room {
        width: 16,
        cells: cells.collect(),
        doors: Vec::from([tilemap::DoorExit {
            key: DoorPlace(3),
            exit: tilemap::DoorLeads::ToAnotherRoom(types::DoorwayId(8)),
        }]),
        radius: Pair {
            x: Wrapping(4),
            y: Wrapping(8),
        },
        sprites: render::budget::Rules::REFERENCE,
        frames: Vec::from([
            frame(0, Frames::of::<2>(), None),
            frame(1, Frames::of::<3>(), Some(EffectOffer::usual(CueId::Door))),
        ]),
        art: art(ink),
        score: score(),
        sounds: sounds(),
        echo_delay: 0,
    }
}

fn art(ink: u8) -> Art {
    let colours = RowColours(std::array::from_fn(|index| match index {
        1 => GOLD,
        2 => GREEN,
        _ => Colour::BLACK,
    }));
    Art {
        tiles: TileSheet(Vec::from([
            Tile(std::array::repeat([ink; 8])),
            Tile(std::array::repeat([2; 8])),
        ])),
        colours: Vec::from([colours]),
    }
}

pub(super) fn frame(picture: u16, hold: Frames, cue: Option<EffectOffer>) -> Frame {
    let look = SpriteLook {
        size: SpriteSize::Small,
        picture: SpritePicture::new(picture).unwrap(),
        colour_row: SpriteSet::FIRST,
        priority: SpritePriority::BEHIND_ALL,
        flip: types::Flip::None,
    };
    let pieces = (0_i16..137).map(|n| SpritePiece {
        offset: PieceOffset::new(
            (n % 16).strict_mul(8),
            i8::try_from((n / 16).strict_mul(8)).unwrap(),
        )
        .unwrap(),
        look,
    });
    let figure = SpriteFigure::new(pieces.collect(), Vec::new()).unwrap();
    Frame {
        hold,
        show: Show { figure, cue },
    }
}

fn sounds() -> Sounds {
    let chime = [0_i8, 2, 5, 7, 4, 1, -1, -2, -1, 0];
    let source = chime.map(i8::cast_unsigned);
    Sounds {
        instruments: Vec::from([Instrument {
            sample: SampleId(0),
            envelope: Envelope {
                attack_decay: 1,
                sustain: 2,
                gain: 3,
            },
            pitch_scale: 256,
        }]),
        samples: Vec::from([SampleSource {
            frames: u32::try_from(source.len()).unwrap(),
            loop_from: Some(2),
            source_sha256: Sha256::digest(source).into(),
        }]),
    }
}

fn score() -> sound::Content {
    let door = sound::EffectBankRow::new(
        CueId::Door,
        sound::SoundGroup::Contact,
        sound::EffectOccasion::Usual,
        sound::CueAllowance::Six,
    );
    let events = Vec::from([
        MusicEvent::Timbre(BELL),
        MusicEvent::Timing {
            duration: MusicTurns(NonZeroU8::new(2).unwrap()),
            articulation: None,
        },
        MusicEvent::Tone(MusicalPitch::new(28).unwrap()),
        MusicEvent::Tone(MusicalPitch::new(34).unwrap()),
        MusicEvent::Complete,
    ]);
    let effects = std::collections::BTreeMap::from([(door.cue, chime())]);
    sound::Content {
        effect_bank: sound::EffectBank::new(&[door]).unwrap(),
        effects,
        tracks: Vec::from([sound::TrackContent {
            phrases: Vec::from([events]),
        }]),
    }
}

fn chime() -> sound::EffectClip {
    let span = sound::EffectSpan {
        duration: sound::EffectTurns(NonZeroU8::new(2).unwrap()),
        pitch: sound::EffectPitch::new(45).unwrap(),
        timbre: BELL,
        motion: None,
    };
    sound::EffectClip {
        parts: Vec::from([sound::EffectPartContent {
            spans: Vec::from([span]),
            loop_start: None,
        }]),
    }
}

fn song() -> sound::SongState {
    let track = sound::TrackState {
        position: sound::TrackPosition::Root { cursor: 0 },
        note: MusicTurns(NonZeroU8::MIN),
        duration: MusicTurns(NonZeroU8::MIN),
        release: 0,
        articulation: 128,
        pitch: MusicalPitch::new(25).unwrap(),
        loudness: sound::Loudness(512),
        ramp: None,
        timbre: BELL,
        offset: sound::PitchOffset::Zero,
        strength: 42,
    };
    sound::SongState {
        tracks: Vec::from([track]),
        mix: sound::SongMix {
            master: sound::Loudness(8000),
            percussion: 0,
            echo_voices: std::collections::BTreeSet::new(),
            echo_left: 0,
            echo_right: 0,
            echo_delay: 0,
            feedback: 0,
            filter: 0,
            echo_enabled: sound::EchoWrites::Disabled,
        },
    }
}

pub(super) fn start(source: Room) -> Run {
    let place = Pair {
        x: px(Wrapping(64)),
        y: px(Wrapping(115)),
    };
    let standing = Samus::appears(place, types::Facing::Right).samus;
    let pose = player::pose::Pose {
        action: player::pose::Action::Falling,
        ..standing.pose
    };
    let player = Samus {
        pose,
        choices: Choices::starting_in(pose),
        vertical: player::movement::Vertical {
            phase: Phase::Falling,
            ..standing.vertical
        },
        ..standing
    };
    Run::start(source, player, song(), Rules::default()).unwrap()
}

pub(super) fn advance(run: &mut Run) -> crate::production::Bus {
    let inputs = MovementInputs {
        sprite_before_movement: player::pose::Sprite::Plain,
        cinematic: MovementCinematic::Inactive,
        pad: types::Buttons::default(),
        pressed: types::Buttons::default(),
        items: types::Set::default(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        elevator: ElevatorMotion::Held,
        parity: types::Parity::Even,
        animation_ends: None,
    };
    let cadence = FrameCadence {
        effects: EffectCadence::AroundService {
            before: TurnCount::ONE,
            after: TurnCount::ONE,
        },
        music: TurnCount::ONE,
    };
    run.advance(inputs, cadence).unwrap()
}
