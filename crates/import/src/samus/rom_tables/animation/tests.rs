use super::{
    AnimationFrame, BySpeed, DelayItem, Instruction, ItemBits, PoseId, decode_delays,
    decode_through, reached,
};
use crate::samus::rom_tables::records::animation::{SCREW_ATTACK_WALL_JUMP_FRAME, WALL_JUMP_FRAME};

#[test]
fn a_looping_list_decodes_every_offset() {
    let list = decode_delays(&[0x02, 0x10, 0xFE, 0x01, 0x55]).unwrap();
    assert_eq!(list.at(AnimationFrame(0)), Some(DelayItem::Delay(2)));
    assert_eq!(list.at(AnimationFrame(1)), Some(DelayItem::Delay(0x10)));
    assert_eq!(
        list.at(AnimationFrame(2)),
        Some(DelayItem::Instruction(Instruction::GoBack(1)))
    );
    assert_eq!(list.at(AnimationFrame(3)), Some(DelayItem::Delay(1)));
    assert_eq!(list.at(AnimationFrame(4)), None);
    assert_eq!(list.byte(AnimationFrame(2)), Some(0xFE));
}

#[test]
fn the_first_nybble_is_ignored_and_operands_are_read() {
    let list = decode_delays(&[0x03, 0x8D, 0x02]).unwrap();
    assert_eq!(
        list.at(AnimationFrame(1)),
        Some(DelayItem::Instruction(Instruction::Transition(PoseId(2))))
    );
    let morph = decode_delays(&[0x01, 0xF9, 0x02, 0x00, 0x1D, 0x31, 0x79, 0x7D]).unwrap();
    assert_eq!(
        morph.at(AnimationFrame(1)),
        Some(DelayItem::Instruction(Instruction::ByItemsAndSpeed {
            items: ItemBits(2),
            without: BySpeed {
                still: PoseId(0x1D),
                moving: PoseId(0x31)
            },
            with: BySpeed {
                still: PoseId(0x79),
                moving: PoseId(0x7D)
            },
        }))
    );
    assert_eq!(
        decode_delays(&[0xF2, 0xFF]).unwrap().at(AnimationFrame(0)),
        Some(DelayItem::Instruction(Instruction::NoOp(0xF2)))
    );
}

#[test]
fn a_wall_jump_reaches_past_its_first_end_and_a_list_without_one_fails() {
    let prefix = [0xFB, 0x05, 0xFF];
    let fixture_len = 0x20;
    let bytes = Vec::from_iter(
        prefix
            .into_iter()
            .chain(std::iter::repeat(0xFF))
            .take(fixture_len),
    );
    let list = decode_delays(&bytes).unwrap();
    assert_eq!(
        list.at(AnimationFrame(0x15)),
        Some(DelayItem::Instruction(Instruction::Loop))
    );
    assert_eq!(list.at(AnimationFrame(0x16)), None);
    assert_eq!(decode_delays(&[0x01; 0x101]), None);
    assert_eq!(decode_delays(&[0x01, 0xFD]), None);
}

#[test]
#[ignore = "requires the player's ROM"]
fn the_delay_lists_decode_as_the_bank_log_says() {
    let cartridge = crate::rom::required_rom();
    let poses = crate::samus::rom_tables::poses(cartridge.lorom()).unwrap();
    let delays = crate::samus::rom_tables::animation::delays(cartridge.lorom(), &poses).unwrap();
    let delay = |pose: u16, frame: u16| delays.of(PoseId(pose))?.at(AnimationFrame(frame));
    assert_eq!(delay(2, 0), Some(DelayItem::Delay(0x0A)));
    assert_eq!(
        delay(2, 4),
        Some(DelayItem::Instruction(Instruction::LoopIfHealthy))
    );
    assert_eq!(
        delay(2, 9),
        Some(DelayItem::Instruction(Instruction::GoBack(4)))
    );
    let turn = delays.of(PoseId(0x25)).unwrap();
    let last = (0..0x10)
        .filter_map(|frame| turn.at(AnimationFrame(frame)))
        .find(|item| matches!(item, DelayItem::Instruction(_)));
    assert_eq!(
        last,
        Some(DelayItem::Instruction(Instruction::AutoJumpTransition(
            PoseId(2)
        )))
    );
    assert_eq!(
        delays.running().at(AnimationFrame(9)),
        Some(DelayItem::Delay(2))
    );
    assert_eq!(
        delays.running().at(AnimationFrame(10)),
        Some(DelayItem::Instruction(Instruction::Loop))
    );
}

#[test]
#[ignore = "requires the player's ROM"]
fn a_spin_jumps_list_runs_on_to_its_wall_jump_frame() {
    let cartridge = crate::rom::required_rom();
    let poses = crate::samus::rom_tables::poses(cartridge.lorom()).unwrap();
    let delays = crate::samus::rom_tables::animation::delays(cartridge.lorom(), &poses).unwrap();
    let delay = |pose: u16, frame: u16| delays.of(PoseId(pose))?.at(AnimationFrame(frame));
    for pose in [0x19, 0x1A, 0x1B, 0x1C] {
        assert_eq!(
            delay(pose, 9),
            Some(DelayItem::Instruction(Instruction::GoBack(8)))
        );
        assert_eq!(delay(pose, 0x0B), Some(DelayItem::Delay(8)));
    }
    for pose in [0x81, 0x82] {
        assert_eq!(
            delay(pose, 0x19),
            Some(DelayItem::Instruction(Instruction::GoBack(0x18)))
        );
        assert_eq!(delay(pose, 0x1B), Some(DelayItem::Delay(8)));
    }
    assert_eq!(reached(&poses, PoseId(0x1A)), Some(WALL_JUMP_FRAME));
    assert_eq!(
        reached(&poses, PoseId(0x81)),
        Some(SCREW_ATTACK_WALL_JUMP_FRAME)
    );
    assert_eq!(reached(&poses, PoseId(1)), None);
}

#[test]
fn a_list_decodes_through_the_frame_reached_past_its_end() {
    let bytes = [0x04, 0xFE, 0x01, 0x08, 0xFF, 0x00];
    let list = decode_delays(&bytes).unwrap();
    assert_eq!(list.len(), 3);
    let through = decode_through(&bytes, Some(AnimationFrame(3))).unwrap();
    assert_eq!(through.at(AnimationFrame(3)), Some(DelayItem::Delay(8)));
    assert_eq!(through.byte(AnimationFrame(3)), Some(8));
}
