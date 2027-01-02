from pathlib import Path, PurePosixPath
from typing import Final, Literal

import pytest
from std.collections import FrozenList, FrozenOrderedSet, OrderedSequence

from sm_tools.shell.interfaces.ci.resolved import (
    Diagnostic,
    Report,
    Site,
    check_coverage,
    findings,
    priority,
    reports_at,
    review_sites,
)

NO_FEATURES: Final = FrozenList[str]()
MEMBERS: Final = FrozenOrderedSet[str]("game")
CRATE: Final = PurePosixPath("/work/crates/game")
CARGO: Final = b"""
{"reason":"compiler-artifact","package_id":"game","target":{"src_path":"/work/crates/game/src/lib.rs"},"manifest_path":"/work/crates/game/Cargo.toml","profile":{"test":true},"features":[]}
{"reason":"build-finished","success":true}
""".strip()


def report(
    *rows: Diagnostic,
    profile: Literal["build", "test"] = "test",
    features: OrderedSequence[str] = NO_FEATURES,
) -> Report:
    return Report(
        schema=2,
        source=CRATE / "src/lib.rs",
        manifest=CRATE / "Cargo.toml",
        profile=profile,
        features=FrozenList.of(features),
        findings=FrozenList.of(rows),
    )


def diagnostic(
    rule: str,
    owner: str,
    source_name: str = "game/src/lib.rs",
) -> Diagnostic:
    return Diagnostic(
        rule=rule,
        site=Site(path=PurePosixPath("/work/crates") / source_name, line=3),
        owner=owner,
        message="bool",
    )


@pytest.mark.parametrize(
    "rule",
    FrozenList(
        "bool-storage",
        "serde-bool-codec",
        "numeric-choice",
        "inventory-boolean-parameter",
        "checked-vector-escape",
        "cloned-wire-vector",
        "domain-arithmetic",
        "duplicate-fixture-enum",
        "filter-map-conversion",
        "keyed-table",
        "narrow-zip-counter",
        "partial-byte-record",
        "redundant-option-default",
        "canonical-unordered",
        "positional-omission",
        "checkpoint-tag",
    ),
)
def test_each_resolved_choice_rule_reaches_the_caller(rule: str) -> None:
    result = findings(
        FrozenList(report(diagnostic(rule, "select_mode"))),
        root=Path("/work"),
    )
    [finding] = result
    assert (finding.rule, str(finding.path), finding.line) == (
        rule,
        "crates/game/src/lib.rs",
        3,
    )


def test_parameter_exclusions_are_specific_to_the_derived_field_visitor_and_codec() -> (
    None
):
    rule = "inventory-boolean-parameter"
    visitor = "<_::<impl serde::Deserialize<'de> for Room>::deserialize::__FieldVisitor as serde::de::Visitor<'de>>::visit_bool"
    encoder = "<&mut encode::Encoder as serde::Serializer>::serialize_bool"
    prior = "<&'e mut encode::Encoder as serde::Serializer>::serialize_bool"
    rows = report(
        diagnostic(rule, visitor),
        diagnostic(rule, encoder, "canonical/src/encode.rs"),
        diagnostic(rule, encoder),
        diagnostic(rule, prior, "canonical/src/encode.rs"),
        diagnostic(rule, "Room::visit_bool"),
        diagnostic(rule, "Actor::serialize_bool", "canonical/src/encode.rs"),
    )
    issues = findings(
        FrozenList(rows),
        root=Path("/work"),
    )
    found = FrozenList.of(issues)

    def name(detail: str) -> str:
        owner, _, _ = detail.partition(" takes")
        return owner

    assert FrozenList.of(name(f.detail) for f in found) == (
        encoder,
        prior,
        "Room::visit_bool",
        "Actor::serialize_bool",
    )


def test_requires_one_report_for_each_cargo_target_and_profile() -> None:
    row = report()
    check_coverage(
        CARGO,
        members=MEMBERS,
        reports=FrozenList(row),
    )
    for rows in (
        (),
        (row, row),
        (report(profile="build"),),
        (report(features=FrozenList("other")),),
    ):
        with pytest.raises(ValueError, match="cover the Cargo targets"):
            check_coverage(CARGO, members=MEMBERS, reports=FrozenList.of(rows))
    with pytest.raises(ValueError, match="cover the Cargo targets"):
        check_coverage(b"", members=MEMBERS, reports=FrozenList())


def test_unknown_report_format_is_a_failed_check(tmp_path: Path) -> None:
    _ = (tmp_path / "33.json").write_text('{"schema":3}', encoding="utf-8")
    with pytest.raises(ValueError, match=r"33\.json"):
        _ = FrozenList.of(reports_at(tmp_path))


@pytest.mark.parametrize(
    "rule",
    FrozenList(
        "construct-expr-index",
        "model-split-choice",
        "model-parallel-sequences",
        "model-optional-cases",
        "model-text-identity",
        "model-quantity-limits",
        "model-derived-field",
    ),
)
def test_clean_rust_review_is_separate_from_the_choice_gate(rule: str) -> None:
    rows = report(
        diagnostic(rule, "step", "clean/actors/src/tail.rs"),
        diagnostic(rule, "fixture", "clean/actors/src/tests.rs"),
        diagnostic(rule, "fixture", "clean/actors/src/tests/tail.rs"),
        diagnostic(rule, "vector", "clean/actors/tests/tail.rs"),
        diagnostic(rule, "adapter"),
        diagnostic("other", "step", "clean/actors/src/tail.rs"),
    )
    reports = FrozenList(rows)
    sites = review_sites(reports, root=Path("/work"))
    assert FrozenList.of(sites) == (
        f"{rule}: crates/clean/actors/src/tail.rs:3: step",
    )
    issues = findings(reports, root=Path("/work"))
    assert not FrozenList.of(issues)


def test_nested_tuple_review_includes_game_wiring() -> None:
    rows = report(
        diagnostic("tuple-arguments", "step", "clean/actors/src/tail.rs"),
        diagnostic("tuple-arguments", "step"),
        diagnostic("tuple-arguments", "fixture", "game/src/tests.rs"),
    )
    sites = review_sites(
        FrozenList(rows),
        root=Path("/work"),
    )
    assert FrozenList.of(sites) == (
        "tuple-arguments: crates/clean/actors/src/tail.rs:3: step",
        "tuple-arguments: crates/game/src/lib.rs:3: step",
    )


def test_optional_guards_come_before_ambiguous_records_and_ordered_offers() -> (
    None
):
    sites = (
        "model-optional-guard: conflicting inputs",
        "model-optional-cases: cases",
        "model-optional-order: independent offers",
    )
    guard, cases, order = sites
    observed = (order, cases, guard)
    assert FrozenList.of(sorted(observed, key=priority)) == sites


def test_known_malformed_encodings_stay_in_codec_tests() -> None:
    rows = report(
        diagnostic("positional-omission", "reject", "canonical/tests/codec.rs"),
    )
    issues = findings(
        FrozenList(rows),
        root=Path("/work"),
    )
    assert not FrozenList.of(issues)


def test_unproven_zip_fails_in_the_model() -> None:
    rule = "zip-pairs-by-position"
    rows = report(
        diagnostic(rule, "step", "clean/actors/src/tail.rs"),
        diagnostic(rule, "fixture", "clean/actors/src/tests.rs"),
        diagnostic(rule, "fixture", "clean/actors/src/tests/tail.rs"),
        diagnostic(rule, "vector", "clean/actors/tests/tail.rs"),
        diagnostic(rule, "adapter"),
    )
    reports = FrozenList(rows)
    [found] = findings(reports, root=Path("/work"))
    assert (found.rule, str(found.path), found.line, found.detail) == (
        rule,
        "crates/clean/actors/src/tail.rs",
        3,
        "bool",
    )
    sites = review_sites(reports, root=Path("/work"))
    assert not FrozenList.of(sites)


def test_authored_case_reviews_include_vectors_and_keep_content_collections_legal() -> (
    None
):
    sequence = "model-test-sequence"
    encoded = "model-encoded-field"
    case = "clean/sound/tests/vectors.rs"
    state = "clean/sound/src/state.rs"
    rows = report(
        diagnostic(sequence, "Trace", case),
        diagnostic(sequence, "Clip", state),
        diagnostic(encoded, "input", case),
        diagnostic(encoded, "restore", state),
        diagnostic(sequence, "adapter"),
        diagnostic(encoded, "adapter"),
    )
    reports = FrozenList(rows)
    sites = review_sites(reports, root=Path("/work"))
    assert FrozenList.of(sites) == (
        f"{sequence}: crates/{case}:3: Trace",
        f"{encoded}: crates/{case}:3: input",
        f"{encoded}: crates/{state}:3: restore",
    )
    issues = findings(reports, root=Path("/work"))
    assert not FrozenList.of(issues)


@pytest.mark.parametrize(
    "area", FrozenList("clean/types", "game", "data", "import")
)
def test_casts_need_a_proven_constant_widening_in_the_engine(area: str) -> None:
    rule = "construct-expr-cast"
    path = f"{area}/src/lib.rs"
    rows = report(
        diagnostic(rule, "convert", path),
        diagnostic("const-widening", "index", path),
        diagnostic(rule, "report", "oracle/src/cli.rs"),
    )
    reports = FrozenList(rows)
    [found] = findings(reports, root=Path("/work"))
    assert (found.rule, str(found.path)) == (rule, f"crates/{path}")
