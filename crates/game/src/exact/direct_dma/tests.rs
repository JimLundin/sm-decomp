use super::*;

#[test]
fn selected_read_at_the_end_of_the_available_span_is_refused_atomically() {
    let mut memory = vec![0xabcd; crate::state::video::VRAM_WORDS];
    let mut transfer = Transfer::new(BusAddress::default().advanced(u16::MAX), VramWord(0), 2);
    transfer
        .advance(&mut memory, &[0x12], TransferPosition::BetweenReads(1))
        .unwrap();
    let held = (transfer, memory.clone());
    assert_eq!(
        transfer.advance(&mut memory, &[0x12], TransferPosition::ReadSelected(1)),
        Err(Fault::Source)
    );
    assert_eq!((transfer, memory), held);
}

#[test]
fn the_last_high_byte_writes_at_drain() {
    let mut memory = vec![0xabcd; crate::state::video::VRAM_WORDS];
    let mut transfer = Transfer::new(BusAddress::default(), VramWord(0), 2);
    transfer
        .advance(
            &mut memory,
            &[0x12, 0x34],
            TransferPosition::BetweenReads(2),
        )
        .unwrap();
    assert_eq!(memory[0], 0xab12);
    assert_eq!(transfer.vram_cursor(), VramWord(0));
    transfer.drain(&mut memory).unwrap();
    assert_eq!(memory[0], 0x3412);
    assert_eq!(transfer.vram_cursor(), VramWord(1));
}
