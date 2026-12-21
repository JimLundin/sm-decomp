from pathlib import Path, PurePosixPath
from typing import Final, Literal

import pytest
from std.collections import FrozenList, FrozenOrderedSet, ReadableSequence

from sm_tools.ci.shell.resolved import (
    SERIALIZER,
    Diagnostic,
    Report,
    Site,
    check_coverage,
    findings,
    reports_at,
)

MEMBERS: Final = FrozenOrderedSet[str](("game",))
CRATE: Final = PurePosixPath("/work/crates/game")
CARGO: Final = b"""
{"reason":"compiler-artifact","package_id":"game","target":{"src_path":"/work/crates/game/src/lib.rs"},"manifest_path":"/work/crates/game/Cargo.toml","profile":{"test":true},"features":[]}
{"reason":"build-finished","success":true}
""".strip()


def report(
    *rows: Diagnostic,
    profile: Literal["build", "test"] = "test",
    features: ReadableSequence[str] = (),
) -> Report:
    return Report(
        schema=2,
        source=CRATE / "src/lib.rs",
        manifest=CRATE / "Cargo.toml",
        profile=profile,
        features=FrozenList(features),
        findings=FrozenList(rows),
    )


def diagnostic(
    rule: str, owner: str, path: str = "game/src/lib.rs"
) -> Diagnostic:
    return Diagnostic(
        rule=rule,
        site=Site(path=PurePosixPath("/work/crates") / path, line=3),
        owner=owner,
        message="bool",
    )


@pytest.mark.parametrize(
    "rule",
    FrozenList((
        "bool-storage",
        "serde-bool-codec",
        "numeric-choice",
        "inventory-boolean-parameter",
    )),
)
def test_each_resolved_choice_rule_reaches_the_caller(rule: str) -> None:
    result = findings(
        FrozenList((report(diagnostic(rule, "select_mode")),)),
        root=Path("/work"),
    )
    (finding,) = result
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
    rows = report(
        diagnostic(rule, visitor),
        diagnostic(rule, SERIALIZER, "canonical/src/encode.rs"),
        diagnostic(rule, SERIALIZER),
        diagnostic(rule, "Room::visit_bool"),
        diagnostic(rule, "Actor::serialize_bool", "canonical/src/encode.rs"),
    )
    found = FrozenList(findings(FrozenList((rows,)), root=Path("/work")))

    def name(detail: str) -> str:
        owner, _, _ = detail.partition(" takes")
        return owner

    assert FrozenList(name(f.detail) for f in found) == (
        SERIALIZER,
        "Room::visit_bool",
        "Actor::serialize_bool",
    )


def test_requires_one_report_for_each_cargo_target_and_profile() -> None:
    row = report()
    check_coverage(CARGO, members=MEMBERS, reports=FrozenList((row,)))
    for rows in (
        (),
        (row, row),
        (report(profile="build"),),
        (report(features=("other",)),),
    ):
        with pytest.raises(ValueError, match="cover the Cargo targets"):
            check_coverage(CARGO, members=MEMBERS, reports=FrozenList(rows))
    with pytest.raises(ValueError, match="cover the Cargo targets"):
        check_coverage(b"", members=MEMBERS, reports=FrozenList())


def test_unknown_report_format_is_a_failed_check(tmp_path: Path) -> None:
    _ = (tmp_path / "33.json").write_text('{"schema":3}', encoding="utf-8")
    with pytest.raises(ValueError, match=r"33\.json"):
        _ = FrozenList(reports_at(tmp_path))
