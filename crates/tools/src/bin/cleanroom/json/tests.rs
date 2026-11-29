use super::parse;

#[test]
fn it_reads_an_event_s_fields_and_nothing_malformed() {
    let event = parse(
        r#"{"type":"result","result":"done \"ok\"\né😀","n":[1,{"a":null}],"is_error":false,"total_cost_usd":1.5e0}"#,
    )
    .unwrap();
    assert_eq!(
        event.get("type").and_then(super::Value::str),
        Some("result")
    );
    assert_eq!(
        event.get("result").and_then(super::Value::str),
        Some("done \"ok\"\n\u{e9}\u{1f600}")
    );
    assert_eq!(
        event.get("is_error").and_then(super::Value::bool),
        Some(false)
    );
    assert_eq!(
        event.get("total_cost_usd").and_then(super::Value::number),
        Some("1.5e0")
    );
    for bad in [
        r#"{"a":1"#,
        r#"{"a":1} x"#,
        r#"{"a" 1}"#,
        "tru",
        r#""open"#,
        "",
    ] {
        assert!(parse(bad).is_none(), "{bad}");
    }
    let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
    assert!(parse(&deep).is_none());
}
