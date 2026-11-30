use super::findings;

#[test]
fn catches_address_pairs_and_literal_fields_across_lines() {
    for code in [
        "make_address(0xb2, 0x8123)",
        "make_address(0xb2_u8, /* Offset. */\n 0x81_23_u16)",
        "BusAddress {\n bank: 0x7e, offset }",
        "BusAddress {\n offset: 0x8123, bank }",
        "data::dma::BusAddress { bank: 0, offset }",
        "BusAddress { bank: (0x7e), offset: (0x9000) }",
        "[make_address(0x7e, 0x9000)]",
    ] {
        assert_eq!(
            findings(code).next().map(|(_, kind)| kind),
            Some("split SNES address literal"),
            "{code}"
        );
    }
}

#[test]
fn catches_byte_slice_admission() {
    for code in [
        "fn admit(wram: &[u8]) {}",
        "fn admit(low_wram: Option<\n &'a [u8]>) {}",
        "fn admit(wram_bank: &mut [u8; PAGE]) {}",
        "fn admit(wram: std::option::Option<&[u8]>) {}",
    ] {
        assert_eq!(
            findings(code).next().map(|(_, kind)| kind),
            Some("raw WRAM slice"),
            "{code}"
        );
    }
}

#[test]
fn permits_typed_sources_and_skips_comments_and_strings() {
    let code = r#"
        let _ = BusAddress { bank: source.bank, offset };
        let _ = "BusAddress { bank: 0x7e, offset }";
        // make_address(0xb2, 0x8123);
        /* fn admit(wram: &[u8]) {} */
        let _: [u16; 2] = [0x7e, 0xffff];
        fn publish(source: &[u8], wram: Buffer) {}
    "#;
    assert!(findings(code).next().is_none());
}
