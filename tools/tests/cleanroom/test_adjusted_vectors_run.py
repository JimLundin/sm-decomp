from json import dumps
from os import pathsep
from shutil import which
from sys import executable
from typing import Final, final
lazy from collections.abc import Callable
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.codec import Json
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
)
from std.result import Err, Ok
lazy from checks.runtime.process import ProcessResult

from sm_tools.core.cleanroom.adjusted_vectors_run import (
    CannotProbeError,
    Owners,
    Proven,
    Unadjusted,
    Unproven,
    Verdict,
    completed_test,
    parameter_entries,
)
from sm_tools.core.engine_runner import CargoPackageId, CargoTarget
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.cleanroom import adjusted_vectors_run
from sm_tools.shell.interfaces.cleanroom.adjusted_vectors_run import (
    TomlTable,
    candidates,
    domains,
    parsed,
    probe,
    probe_test,
    prove,
    reviewed,
    rule_owners,
    rules_of,
    vectors,
)
from tests.receipts import saved_receipt
from tests.test_engine_runner import artifact, cargo_calls, fake_cargo

FIXTURES: Final = ROOT / "tools/cleanroom/adjusted_vectors_fixtures"
NONE: Final[FrozenList[str]] = FrozenList()
STEP: Final = FrozenOrderedSet[str]("Step")
MARGIN: Final = FrozenOrderedSet[str]("Margin")
STEP_OWNERS: Final[Owners] = FrozenOrderedDict.of({"step": STEP})

SPEC: Final = """\
### Fixed
- switch: none.

### Step
- switch: **Parameter**, the step (params).

### Margin
- switch: parameter.
"""

REFERENCE: Final = """\
[[vector]]
id = "reference"
entries = ["Fixed", "Step", "Margin"]
before = 2
after = 3
"""

GOOD: Final = b"running 1 test\ntest direct ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s\n"
PASSED: Final = b"running 2 tests\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n"
FAILED: Final = b"running 2 tests\ntest result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n"


def vector(body: str) -> str:
    return REFERENCE + "\n[[vector]]\n" + body


def integer[T](
    row: OrderedMapping[str, T],
    key: str,
    default: int = 0,
) -> int:
    value = row.get(key, default)
    assert isinstance(value, int)
    return value


def rules(row: TomlTable) -> OrderedMapping[str, object]:
    match row.get("rules"):
        case dict() as found:
            return FrozenOrderedDict[str, object](source=found.items())
        case _:
            return FrozenOrderedDict[str, object]()


@final
class Log[T]:
    def __init__(self) -> None:
        self._entries: FrozenList[T] = FrozenList()

    def add(self, entry: T) -> None:
        self._entries = FrozenList(*self._entries, entry)

    def entries(self) -> FrozenList[T]:
        return self._entries


def ids(text: str) -> OrderedSequence[str]:
    return FrozenList.of(str(row.get("id")) for row in vectors(text))


def first[T](items: OrderedSequence[T]) -> T:
    item, *_ = items
    return item


def second[T](items: OrderedSequence[T]) -> T:
    _, item, *_ = items
    return item


def last[T](items: OrderedSequence[T]) -> T:
    *_, item = items
    return item


def model(step_rule: str = "step", id_ends: str = "") -> Callable[[str], bool]:
    def answer(text: str) -> bool:
        found = ids(text)
        return (
            len(FrozenOrderedSet.of(found)) == len(found)
            and all(i.endswith(id_ends) for i in found)
            and all(
                integer(row, "after")
                == integer(row, "before") + integer(rules(row), step_rule, 1)
                for row in vectors(text)
            )
        )

    return answer


FAKE_TEST: Final = """import json, os, sys, tomllib
with open(os.environ.get("SM_VECTOR_FILE", {committed!r}), "rb") as vectors:
    TEXT = vectors.read()
rows = tomllib.loads(TEXT.decode())["vector"]
with open({receipt!r}, "a") as receipt:
    receipt.write(json.dumps([sys.argv[1:], TEXT.decode().rstrip()]) + "\\n")
if "rules" not in rows[-1] and {step_rule!r} == "crash":
    sys.exit(126)
ok = all(row["after"] == row["before"] + row.get("rules", {{}}).get("step", 1) for row in rows)
name = sys.argv[1] if len(sys.argv) > 1 else "direct"
status = "ok" if ok else "FAILED"
print("running 1 test")
print(f"test {{name}} ... {{status}}")
print(f"test result: {{status}}. {{int(ok)}} passed; {{int(not ok)}} failed; 0 ignored; "
      "0 measured; 0 filtered out; finished in 0.00s")
sys.exit(0 if ok else 101)
"""


def fake_test(
    directory: Path,
    committed: Path,
    receipt: Path,
    step_rule: str = "step",
) -> Path:
    binary = directory / "vectors-fake"
    source = FAKE_TEST.format(
        committed=str(committed), receipt=str(receipt), step_rule=step_rule
    )
    _ = binary.write_text(f"#!{executable}\n{source}")
    binary.chmod(0o755)
    return binary


def receipt_row(line: str) -> tuple[FrozenList[str], str]:
    arguments, text = decoded(
        Json(tuple[FrozenList[str], str]).parse(line), "probe receipt"
    )
    return arguments, text


def receipts(receipt: Path) -> OrderedSequence[tuple[FrozenList[str], str]]:
    return FrozenList.of(
        receipt_row(line)
        for line in receipt.read_text(encoding="utf-8").splitlines()
    )


def proof_of(
    text: str,
    step_rule: str = "step",
    id_ends: str = "",
) -> OrderedMapping[str, Verdict]:
    return prove(
        text,
        entries=parameter_entries(SPEC),
        owners=FrozenOrderedDict.of({"step": STEP, "margin": MARGIN}),
        run=model(step_rule, id_ends),
    )


def demo(root: Path, text: str, selection: str | None) -> Path:
    spec = root / "docs/behaviours/game/demo.md"
    spec.parent.mkdir(parents=True)
    _ = spec.write_text("### Step\n- switch: Parameter.\n", newline="\n")
    metadata = root / "tools/cleanroom/adjusted_rule_owners/demo.toml"
    metadata.parent.mkdir(parents=True)
    probe = f'[probe]\ntest = "{selection}"\n' if selection is not None else ""
    _ = metadata.write_text(f'[owners]\nstep = ["Step"]\n{probe}', newline="\n")
    (root / "crates/clean/demo").mkdir(parents=True)
    path = root / "scenarios/vectors/demo.toml"
    path.parent.mkdir(parents=True)
    _ = path.write_bytes(text.encode())
    return path


def test_the_spec_names_its_parameter_entries() -> None:
    assert parameter_entries(SPEC) == ("Step", "Margin")


def test_a_vector_that_fails_at_the_reference_rules_proves_its_entry() -> None:
    inline = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    )
    expected = FrozenOrderedDict.of({
        "Step": Proven(vector="adjusted", shared_with=NONE),
        "Margin": Unadjusted(),
    })
    assert proof_of(inline) == expected
    table = vector(
        'id = "adjusted"\nentries = [\n  "Step",\n]\nbefore = 2\nafter = 5\n\n[vector.rules]\nstep = 3\n'
    )
    assert proof_of(table) == expected


def test_empty_rules_adjust_nothing() -> None:
    empty = vector(
        'id = "empty"\nentries = ["Step"]\nrules = {}\nbefore = 2\nafter = 3\n'
    )
    assert proof_of(empty) == FrozenOrderedDict.of({
        "Step": Unadjusted(),
        "Margin": Unadjusted(),
    })


def test_the_reference_value_proves_nothing() -> None:
    same = vector(
        'id = "same"\nentries = ["Step"]\nrules = { step = 1 }\nbefore = 2\nafter = 3\n'
    )
    assert proof_of(same) == FrozenOrderedDict.of({
        "Step": Unproven(),
        "Margin": Unadjusted(),
    })


def test_a_rule_the_case_does_not_reach_proves_nothing() -> None:
    other = vector(
        'id = "other"\nentries = ["Step"]\nrules = { margin = 9 }\nbefore = 2\nafter = 3\n'
    )
    assert proof_of(other) == FrozenOrderedDict.of({
        "Step": Unproven(),
        "Margin": Unadjusted(),
    })


def test_a_later_vector_proves_what_an_earlier_one_does_not() -> None:
    both = vector(
        'id = "same"\nentries = ["Step"]\nrules = { step = 1 }\nbefore = 2\nafter = 3\n\n[[vector]]\nid = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    )
    assert proof_of(both) == FrozenOrderedDict.of({
        "Step": Proven(vector="adjusted", shared_with=NONE),
        "Margin": Unadjusted(),
    })


def test_a_vector_of_its_own_is_preferred_and_a_shared_one_says_so() -> None:
    shared = vector(
        'id = "shared"\nentries = ["Step", "Margin"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n\n[[vector]]\nid = "own"\nentries = ["Fixed", "Step"]\nrules = { step = 4 }\nbefore = 2\nafter = 6\n'
    )
    assert proof_of(shared) == FrozenOrderedDict.of({
        "Step": Proven(vector="own", shared_with=NONE),
        "Margin": Unproven(),
    })


def test_a_model_that_ignores_the_rule_fails_before_any_probe() -> None:
    adjusted = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    )
    with pytest.raises(CannotProbeError):
        _ = proof_of(adjusted, step_rule="ignored")


def test_a_test_that_refuses_the_copy_itself_proves_nothing() -> None:
    shared_id = vector(
        'id = "x-d"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    ).replace('"reference"', '"x-d"', 1)
    strict = shared_id.replace(
        'id = "x-d"\nentries = ["Step"]', 'id = "y-d"\nentries = ["Step"]'
    )
    with pytest.raises(CannotProbeError):
        _ = proof_of(strict, id_ends="-d")


def test_a_fixed_count_adapter_accepts_control_and_refutes_reference() -> None:
    text = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    )
    run_model = model()
    observed = Log[tuple[OrderedSequence[str], bool]]()

    def fixed_count_adapter(probed: str) -> bool:
        passed = len(vectors(probed)) == 2 and run_model(probed)
        observed.add((ids(probed), passed))
        return passed

    assert prove(
        text,
        entries=FrozenList("Step"),
        owners=STEP_OWNERS,
        run=fixed_count_adapter,
    ) == FrozenOrderedDict.of({
        "Step": Proven(vector="adjusted", shared_with=NONE)
    })
    assert observed.entries() == (
        (("reference", "adjusted"), True),
        (("reference", "adjusted-probe"), False),
        (("reference", "adjusted-probe"), True),
    )


def test_dependent_failure_cannot_credit_an_ignored_direct_parameter() -> None:
    for step, after, expected in (
        (3, 3, Unproven()),
        (3, 5, Proven(vector="adjusted", shared_with=NONE)),
    ):
        text = vector(
            f'id = "adjusted"\nentries = ["Step"]\nrules = {{ step = {step} }}\nbefore = 2\nafter = {after}\n'
        )
        linked = (
            text
            + f'[[dependent]]\nbase = "adjusted"\nrules = {{ step = {step} }}\n'
        )
        dependent = parsed(linked, what="the vector file").get("dependent")
        reads = "ignored" if after == 3 else "step"

        def direct(
            probed: str,
            dependent: object = dependent,
            reads: str = reads,
        ) -> bool:
            assert (
                parsed(probed, what="the probe").get("dependent") == dependent
            )
            return model(reads)(probed)

        assert prove(
            linked,
            entries=FrozenList("Step"),
            owners=STEP_OWNERS,
            run=direct,
        ) == FrozenOrderedDict.of({"Step": expected})


def failing_at(call: int) -> Callable[[str], bool]:
    calls = Log[str]()

    def direct(probed: str) -> bool:
        calls.add(probed)
        if len(calls.entries()) == call:
            message = "runner failure"
            raise CannotProbeError(message)
        return model()(probed)

    return direct


def never_passes(_probed: str) -> bool:
    return False


def test_a_failed_baseline_or_a_runner_error_refuses() -> None:
    text = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    )
    for failure_call in (1, 2, 3):
        with pytest.raises(CannotProbeError):
            _ = prove(
                text,
                entries=FrozenList("Step"),
                owners=STEP_OWNERS,
                run=failing_at(failure_call),
            )
    with pytest.raises(CannotProbeError):
        _ = prove(
            text,
            entries=FrozenList("Step"),
            owners=STEP_OWNERS,
            run=never_passes,
        )


def test_exact_selection_requires_one_named_nonignored_completed_test() -> None:
    passed, refused = True, False
    assert completed_test(
        GOOD, returncode=0, failure_code=101, selected="direct"
    ) == Ok(passed)
    failed = (
        GOOD
        .replace(b"... ok", b"... FAILED")
        .replace(b"result: ok", b"result: FAILED")
        .replace(b"1 passed", b"0 passed")
        .replace(b"0 failed", b"1 failed")
    )
    assert completed_test(
        failed, returncode=101, failure_code=101, selected="direct"
    ) == Ok(refused)
    for printed in (
        GOOD.replace(b"direct", b"wrong"),
        GOOD
        .replace(b"direct ... ok", b"direct ... ignored")
        .replace(b"1 passed", b"0 passed")
        .replace(b"0 ignored", b"1 ignored"),
        GOOD.replace(b"running 1", b"running 0").replace(
            b"1 passed", b"0 passed"
        ),
        GOOD.replace(b"test direct ... ok\n", b""),
    ):
        assert isinstance(
            completed_test(
                printed, returncode=0, failure_code=101, selected="direct"
            ),
            Err,
        )


VECTOR_COMMAND: Final = (
    "from pathlib import Path; from sys import argv; "
    "from sm_tools.shell.interfaces.cleanroom.adjusted_vectors_run import run; "
    "raise SystemExit(run(argv[1:], root=Path.cwd()))"
)


def vector_command(root: Path, *arguments: str) -> ProcessResult:
    tools = root / "tools-bin"
    path = str(Path(which("git") or "/usr/bin/git").parent)
    environment = FrozenOrderedDict.of({
        "PATH": f"{tools}{pathsep}{path}",
        "PYTHONPATH": str(ROOT / "tools/src"),
        "GIT_AUTHOR_NAME": "vectors fixture",
        "GIT_AUTHOR_EMAIL": "fixture@invalid",
        "GIT_COMMITTER_NAME": "vectors fixture",
        "GIT_COMMITTER_EMAIL": "fixture@invalid",
    })
    return run(
        executable,
        "-c",
        VECTOR_COMMAND,
        *arguments,
        cwd=str(root),
        env=environment,
    )


def cargo_for(
    root: Path,
    *,
    crate: str,
    vector_file: Path,
    binary: Path,
) -> Path:
    _ = output("git", "init", "-q", cwd=root, check=True)
    _ = output(
        "git",
        "-c",
        "user.name=fixture",
        "-c",
        "user.email=fixture@invalid",
        "commit",
        "--allow-empty",
        "-qm",
        "Fixture",
        cwd=root,
        check=True,
    )
    crate_path = root / "crates/clean" / crate
    package = f"path+{crate_path.as_uri()}#{crate}@0.1.0"
    metadata = (
        '{"packages":[{"id":'
        + dumps(package)
        + ',"name":'
        + dumps(crate)
        + ',"manifest_path":'
        + dumps(str(crate_path / "Cargo.toml"))
        + "}]}"
    )
    report = artifact(package, crate, binary, kind="lib")
    checked = root / "build-input.toml"
    return fake_cargo(
        root / "tools-bin",
        action=(
            f'if sys.argv[1] == "metadata":\n'
            f"    print({metadata!r})\n"
            "    sys.exit(0)\n"
            'assert sys.argv[1] == "test" and "--lib" in sys.argv\n'
            f"Path({str(checked)!r}).write_bytes(Path({str(vector_file)!r}).read_bytes())\n"
            f"print({report!r})"
        ),
    )


def test_one_build_answers_every_probe_of_its_vectors(
    tmp_path: Path,
) -> None:
    text = (
        vector(
            'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
        )
        + '[[dependent]]\nbase = "adjusted"\n'
    )
    path = demo(tmp_path, text, "direct")
    receipt = tmp_path / "receipt"
    cargo = cargo_for(
        tmp_path,
        crate="demo",
        vector_file=path,
        binary=fake_test(tmp_path, path, receipt),
    )
    done = vector_command(tmp_path, "demo")

    assert done.returncode == 0, done.stderr
    assert (
        "adjusted: demo: Step depends on its rules in adjusted" in done.stdout
    )
    assert path.read_bytes() == text.encode()
    assert (tmp_path / "build-input.toml").read_bytes() == text.encode()
    assert sum("test" in call.command for call in cargo_calls(cargo)) == 1
    aggregate = tmp_path / "target/engine-runs/vectors.toml"
    assert saved_receipt(aggregate).passed
    runs = receipts(receipt)
    assert [arguments for arguments, _ in runs] == [
        (),
        ("direct", "--exact"),
        ("direct", "--exact"),
        ("direct", "--exact"),
    ]
    assert [second(ids(t)) for _, t in runs] == [
        "adjusted",
        "adjusted",
        "adjusted-probe",
        "adjusted-probe",
    ]
    assert ["rules" in second(vectors(t)) for _, t in runs] == [
        True,
        True,
        False,
        True,
    ]


def test_a_probe_reaches_the_test_through_its_own_file(tmp_path: Path) -> None:
    committed = vector('id = "a"\nbefore = 2\nafter = 3\n')
    probed = vector('id = "b"\nbefore = 2\nafter = 4\n')
    path = tmp_path / "demo.toml"
    _ = path.write_text(committed, encoding="utf-8")
    receipt = tmp_path / "receipt"
    binary = fake_test(tmp_path, path, receipt)
    scratch = tmp_path / "scratch"
    scratch.mkdir()
    command = (
        "from pathlib import Path; from sys import argv; "
        "from sm_tools.shell.interfaces.cleanroom.adjusted_vectors_run import file_runs, passes; "
        "binary, root, scratch, probed = argv[1:]; "
        "assert passes(Path(binary), cwd=Path(root), selection=None); "
        "assert not file_runs(Path(binary), cwd=Path(root), selection=None, scratch=Path(scratch))(probed)"
    )
    environment = FrozenOrderedDict.of({
        "PYTHONPATH": str(ROOT / "tools/src"),
        "SM_VECTOR_FILE": str(tmp_path / "stale.toml"),
    })
    status = output(
        executable,
        "-c",
        command,
        str(binary),
        str(tmp_path),
        str(scratch),
        probed,
        env=environment,
    )
    assert status.returncode == 0, status.stderr.decode()
    assert [t for _, t in receipts(receipt)] == [
        committed.rstrip(),
        probed.rstrip(),
    ]
    assert path.read_text(encoding="utf-8") == committed


def test_linked_files_require_valid_reviewed_test_selection() -> None:
    text = REFERENCE + '[[dependent]]\nbase = "reference"\n'
    owners = '[owners]\nstep = ["Step"]\n'
    assert probe_test(None, domain="demo", text=REFERENCE) is None
    for unselected in (None, reviewed(owners, domain="demo")):
        with pytest.raises(CannotProbeError):
            _ = probe_test(unselected, domain="demo", text=text)
    for selection in (
        'test = ""\n',
        "test = 3\n",
        'test = "direct --ignored"\n',
        "",
    ):
        with pytest.raises(CannotProbeError):
            _ = reviewed(f"{owners}[probe]\n{selection}", domain="demo")
    selected = reviewed(
        f'{owners}[probe]\ntest = "vectors::direct"\n', domain="demo"
    )
    assert probe_test(selected, domain="demo", text=text) == "vectors::direct"
    assert rule_owners(
        selected, domain="demo", required=True
    ) == FrozenOrderedDict.of({"step": STEP})
    moved = reviewed(
        f'{owners}[probe]\ntest = "vectors::other"\n', domain="demo"
    )
    assert probe_test(moved, domain="demo", text=text) == "vectors::other"
    assert rule_owners(
        moved, domain="demo", required=True
    ) == FrozenOrderedDict.of({"step": STEP})


def expected_row(
    row: TomlTable,
    without: OrderedSequence[str] | None,
) -> OrderedMapping[str, object]:
    renamed: FrozenOrderedDict[str, object] = FrozenOrderedDict.of({
        **row,
        "id": "adjusted-probe",
    })
    if without is None:
        return renamed
    dropped = FrozenOrderedSet.of(without or rules(row))
    left = FrozenOrderedDict.of_pairs(
        (rule, value)
        for rule, value in rules(row).items()
        if rule not in dropped
    )
    kept = FrozenOrderedDict.of_pairs(
        (key, value) for key, value in renamed.items() if key != "rules"
    )
    return FrozenOrderedDict.of({**kept, "rules": left}) if left else kept


def expected_file(
    text: str,
    *,
    without: OrderedSequence[str] | None,
) -> FrozenOrderedDict[str, object]:
    before, row, *after = vectors(text)
    return FrozenOrderedDict.of({
        **parsed(text, what="the vector file"),
        "vector": FrozenList(before, expected_row(row, without), *after),
    })


def probed_file(probed: str) -> FrozenOrderedDict[str, object]:
    return FrozenOrderedDict.of({
        **parsed(probed, what="the probe"),
        "vector": vectors(probed),
    })


def test_replacement_preserves_all_other_parsed_content() -> None:
    for rule_lines in ("rules = { step = 3 }\n", "[vector.rules]\nstep = 3\n"):
        text = (
            'title = "globals"\n[settings]\ncount = 7\n[[annotation]]\nid = "before"\n'
            + REFERENCE
            + '\n[[vector]]\nid = "adjusted"\nentries = ["Step"]\nbefore = 2\nafter = 5\n'
            + rule_lines
            + '[vector.note]\nid = "nested-id"\ntext = "keep"\n[[annotation]]\nid = "between"\n[[vector]]\nid = "later"\nentries = ["Fixed"]\nbefore = 5\nafter = 6\n[[annotation]]\nid = "after"\n'
        )
        candidate = first(candidates(text))
        for keep_rules in (False, True):
            probed = probe(text, candidate=candidate, keep_rules=keep_rules)
            expected = expected_file(
                text, without=None if keep_rules else FrozenList()
            )
            assert probed_file(probed) == expected


def test_a_probe_id_collision_is_refused() -> None:
    text = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    ).replace('"reference"', '"adjusted-probe"')
    with pytest.raises(CannotProbeError):
        _ = proof_of(text)


def test_replacing_a_probe_with_malformed_rules_refuses_the_probe() -> None:
    with pytest.raises(CannotProbeError):
        _ = rules_of(FrozenOrderedDict.of({"rules": 1}))


def test_two_overrides_do_not_credit_an_ignored_parameter() -> None:
    text = vector(
        'id = "shared"\nentries = ["Step", "Margin"]\nrules = { step = 3, margin = 9 }\nbefore = 2\nafter = 5\n'
    )
    assert proof_of(text) == FrozenOrderedDict.of({
        "Step": Proven(
            vector="shared",
            shared_with=FrozenList("Margin"),
        ),
        "Margin": Unproven(),
    })


def test_shared_vector_proves_each_executed_parameter_separately() -> None:
    text = vector(
        'id = "shared"\nentries = ["Step", "Margin"]\nrules = { step = 3, margin = 9 }\nbefore = 2\nafter = 14\n'
    )
    probes = Log[OrderedMapping[str, object]]()

    def answer(probed: str) -> bool:
        rows = vectors(probed)
        candidate = second(rows)
        probes.add(rules(candidate))
        return len(rows) == 2 and all(
            integer(row, "after")
            == integer(row, "before")
            + integer(rules(row), "step", 1)
            + integer(rules(row), "margin", 0)
            for row in rows
        )

    owners: Owners = FrozenOrderedDict.of({"step": STEP, "margin": MARGIN})
    assert prove(
        text, entries=FrozenList("Step", "Margin"), owners=owners, run=answer
    ) == FrozenOrderedDict.of({
        "Step": Proven(
            vector="shared",
            shared_with=FrozenList("Margin"),
        ),
        "Margin": Proven(
            vector="shared",
            shared_with=FrozenList("Step"),
        ),
    })
    assert {"margin": 9} in probes.entries()
    assert {"step": 3} in probes.entries()


def test_missing_unknown_or_ambiguous_ownership_refuses() -> None:
    text = vector(
        'id = "shared"\nentries = ["Step", "Margin"]\nrules = { step = 3, margin = 9 }\nbefore = 2\nafter = 5\n'
    )
    unknown = FrozenOrderedSet[str]("Unknown")
    both = FrozenOrderedSet[str]("Step", "Margin")
    owners = FrozenList[Owners](
        FrozenOrderedDict[str, FrozenOrderedSet[str]](),
        FrozenOrderedDict.of({"step": STEP, "margin": unknown}),
        FrozenOrderedDict.of({"step": STEP, "margin": both}),
    )
    for owned in owners:
        with pytest.raises(CannotProbeError):
            _ = prove(
                text,
                entries=FrozenList("Step", "Margin"),
                owners=owned,
                run=model(),
            )


def test_the_owners_check_refuses_an_unowned_override_and_runs_no_test(
    tmp_path: Path,
) -> None:
    spec = tmp_path / "docs/behaviours/game/demo.md"
    spec.parent.mkdir(parents=True)
    _ = spec.write_text(SPEC, newline="\n")
    path = tmp_path / "scenarios/vectors/demo.toml"
    path.parent.mkdir(parents=True)
    _ = path.write_text(
        vector(
            'id = "shared"\nentries = ["Step", "Margin"]\nrules = { step = 3, margin = 9 }\nbefore = 2\nafter = 5\n'
        ),
        newline="\n",
    )
    metadata = tmp_path / "tools/cleanroom/adjusted_rule_owners/demo.toml"
    metadata.parent.mkdir(parents=True)
    _ = cargo_for(
        tmp_path, crate="demo", vector_file=path, binary=tmp_path / "unused"
    )
    for owners, refused in (
        ('step = ["Step"]\n', True),
        ('step = ["Step"]\nmargin = ["Margin"]\n', False),
    ):
        _ = metadata.write_text("[owners]\n" + owners, newline="\n")
        owner_check = vector_command(tmp_path, "--owners", "demo")
        assert owner_check.returncode == (2 if refused else 0)
    assert not (tmp_path / "tools-bin/calls.jsonl").exists()


def test_a_shared_rule_owner_is_proven_only_by_separate_entry_witnesses() -> (
    None
):
    text = vector(
        'id = "step"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n\n[[vector]]\nid = "margin"\nentries = ["Margin"]\nrules = { step = 4 }\nbefore = 2\nafter = 6\n'
    )
    owners: Owners = FrozenOrderedDict.of({
        "step": FrozenOrderedSet[str]("Step", "Margin")
    })
    assert prove(
        text, entries=FrozenList("Step", "Margin"), owners=owners, run=model()
    ) == FrozenOrderedDict.of({
        "Step": Proven(vector="step", shared_with=NONE),
        "Margin": Proven(vector="margin", shared_with=NONE),
    })


def test_runner_error_after_a_probe_propagates() -> None:
    text = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
    )
    calls = Log[str]()

    def answer(probed: str) -> bool:
        calls.add(probed)
        if len(calls.entries()) == 2:
            raise ConnectionResetError
        return True

    with pytest.raises(ConnectionResetError):
        _ = prove(
            text,
            entries=FrozenList("Step"),
            owners=STEP_OWNERS,
            run=answer,
        )


def test_selective_replacement_preserves_nested_unrelated_overrides() -> None:
    for rule_lines in (
        "rules = { step = 3, margin = { values = [9, 8] } }\n",
        "[vector.rules]\nstep = 3\n[vector.rules.margin]\nvalues = [9, 8]\n",
    ):
        text = vector(
            'id = "adjusted"\nentries = ["Step", "Margin"]\nbefore = 2\nafter = 5\n'
            + rule_lines
        )
        candidate = first(candidates(text))
        probed = probe(
            text,
            candidate=candidate,
            keep_rules=False,
            remove_rules=FrozenOrderedSet("step"),
        )
        assert probed_file(probed) == expected_file(
            text,
            without=FrozenList("step"),
        )


def test_ownership_metadata_is_required_only_when_adjusted_candidates_exist() -> (
    None
):
    assert (
        rule_owners(None, domain="demo", required=False) == FrozenOrderedDict()
    )
    with pytest.raises(CannotProbeError):
        _ = rule_owners(None, domain="demo", required=True)
    for text in (
        '[owners]\nstep = "Step"\n',
        "[owners]\nstep = [3]\n",
        '[probe]\ntest = "direct"\n',
    ):
        with pytest.raises(CannotProbeError):
            _ = reviewed(text, domain="demo")
    found = reviewed('[owners]\nstep = ["Step"]\n', domain="demo")
    assert rule_owners(
        found, domain="demo", required=True
    ) == FrozenOrderedDict.of({"step": STEP})


def test_completed_nonempty_test_results_are_the_only_model_answers() -> None:
    passed, refused = True, False
    for failure_code in (1, 101):
        assert completed_test(
            PASSED, returncode=0, failure_code=failure_code
        ) == Ok(passed)
        assert completed_test(
            FAILED, returncode=failure_code, failure_code=failure_code
        ) == Ok(refused)
        for code, printed in (
            (126, FAILED),
            (2, FAILED),
            (-9, FAILED),
            (1, PASSED),
            (0, FAILED),
            (0, b""),
            (0, PASSED + PASSED),
            (0, PASSED.replace(b"running 2", b"running 3")),
            (
                0,
                PASSED.replace(b"running 2", b"running 0").replace(
                    b"2 passed", b"0 passed"
                ),
            ),
            (
                0,
                PASSED.replace(b"2 passed", b"0 passed").replace(
                    b"0 ignored", b"2 ignored"
                ),
            ),
        ):
            assert isinstance(
                completed_test(
                    printed, returncode=code, failure_code=failure_code
                ),
                Err,
            )


def test_reference_only_crash_or_launch_failure_cannot_prove_a_parameter(
    tmp_path: Path,
) -> None:
    text = vector(
        'id = "adjusted"\nentries = ["Step"]\nrules = { step = 1 }\nbefore = 2\nafter = 3\n'
    )
    path = demo(tmp_path, text, None)
    receipt = tmp_path / "receipt"

    binary = fake_test(tmp_path, path, receipt, "crash")
    _ = cargo_for(tmp_path, crate="demo", vector_file=path, binary=binary)
    done = vector_command(tmp_path, "demo")
    assert done.returncode == 2
    assert ["rules" in last(vectors(t)) for _, t in receipts(receipt)] == [
        True,
        True,
        False,
    ]
    assert path.read_text(encoding="utf-8") == text
    aggregate = tmp_path / "target/engine-runs/vectors.toml"
    assert not saved_receipt(aggregate).passed

    binary.unlink()
    unlaunchable = vector_command(tmp_path, "demo")
    assert unlaunchable.returncode == 2
    assert path.read_text(encoding="utf-8") == text


def test_linux_selects_dedicated_vectors_or_library_adapter(
    tmp_path: Path,
) -> None:
    tests = tmp_path / "crates/clean/demo/tests"
    tests.mkdir(parents=True)
    assert adjusted_vectors_run.test_target(
        "demo", crate="demo", root=tmp_path, package=CargoPackageId("demo-id")
    ) == CargoTarget(
        package_id=CargoPackageId("demo-id"), name="demo", kind="lib", test=True
    )
    _ = (tests / "other.rs").write_text(
        "// Invented target.\n", encoding="utf-8"
    )
    assert adjusted_vectors_run.test_target(
        "demo", crate="demo", root=tmp_path, package=CargoPackageId("demo-id")
    ) == CargoTarget(
        package_id=CargoPackageId("demo-id"), name="demo", kind="lib", test=True
    )
    _ = (tests / "vectors.rs").write_text(
        "// Invented vector adapter.\n", encoding="utf-8"
    )
    assert adjusted_vectors_run.test_target(
        "demo", crate="demo", root=tmp_path, package=CargoPackageId("demo-id")
    ) == CargoTarget(
        package_id=CargoPackageId("demo-id"),
        name="vectors",
        kind="test",
        test=True,
    )


def test_nested_vectors_select_the_integration_target(tmp_path: Path) -> None:
    tests = tmp_path / "crates/clean/demo/tests/vectors"
    tests.mkdir(parents=True)
    _ = (tests / "main.rs").write_text(
        "// Invented vector adapter.\n", encoding="utf-8"
    )
    assert adjusted_vectors_run.test_target(
        "demo", crate="demo", root=tmp_path, package=CargoPackageId("demo-id")
    ) == CargoTarget(
        package_id=CargoPackageId("demo-id"),
        name="vectors",
        kind="test",
        test=True,
    )


def test_a_domain_in_another_crate_selects_its_own_vector_target(
    tmp_path: Path,
) -> None:
    tests = tmp_path / "crates/clean/area/tests"
    tests.mkdir(parents=True)
    _ = (tests / "vectors.rs").write_text(
        "// Invented vector adapter of another domain.\n", encoding="utf-8"
    )
    assert adjusted_vectors_run.test_target(
        "demo-one",
        crate="area",
        root=tmp_path,
        package=CargoPackageId("area-id"),
    ) == CargoTarget(
        package_id=CargoPackageId("area-id"), name="area", kind="lib", test=True
    )
    _ = (tests / "demo_one_vectors.rs").write_text(
        "// Invented vector adapter.\n", encoding="utf-8"
    )
    assert adjusted_vectors_run.test_target(
        "demo-one",
        crate="area",
        root=tmp_path,
        package=CargoPackageId("area-id"),
    ) == CargoTarget(
        package_id=CargoPackageId("area-id"),
        name="demo_one_vectors",
        kind="test",
        test=True,
    )
    (tests / "demo_two_vectors").mkdir()
    _ = (tests / "demo_two_vectors/main.rs").write_text(
        "// Invented vector adapter.\n", encoding="utf-8"
    )
    assert adjusted_vectors_run.test_target(
        "demo-two",
        crate="area",
        root=tmp_path,
        package=CargoPackageId("area-id"),
    ) == CargoTarget(
        package_id=CargoPackageId("area-id"),
        name="demo_two_vectors",
        kind="test",
        test=True,
    )


def test_the_model_entry_names_the_crate_and_one_target_serves_one_domain(
    tmp_path: Path,
) -> None:
    for name in ("demo-one", "demo-two"):
        spec = tmp_path / f"docs/behaviours/game/{name}.md"
        spec.parent.mkdir(parents=True, exist_ok=True)
        _ = spec.write_text("### Step\n", newline="\n")
        path = tmp_path / f"scenarios/vectors/{name}.toml"
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text("", newline="\n")
    (tmp_path / "crates/clean/area/tests").mkdir(parents=True)
    plan = tmp_path / "docs/architecture/domains.toml"
    plan.parent.mkdir(parents=True)
    _ = plan.write_text(
        """[[model]]
name = "demo-one"
crate = "area"

[[model]]
name = "demo-two"
crate = "area"
""",
        newline="\n",
    )
    assert adjusted_vectors_run.domains(tmp_path) == ("demo-one", "demo-two")

    _ = cargo_for(
        tmp_path,
        crate="area",
        vector_file=tmp_path / "scenarios/vectors/demo-one.toml",
        binary=tmp_path / "unused",
    )
    result = vector_command(tmp_path, "demo-one", "demo-two")
    assert result.returncode == 2
    assert not (tmp_path / "build-input.toml").exists()


def test_owners_selects_the_check_and_its_domains(tmp_path: Path) -> None:
    for domain in ("alpha", "beta"):
        spec = tmp_path / f"docs/behaviours/game/{domain}.md"
        spec.parent.mkdir(parents=True, exist_ok=True)
        _ = spec.write_text(
            "### Step\n- switch: Parameter.\n", encoding="utf-8"
        )
        path = tmp_path / f"scenarios/vectors/{domain}.toml"
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text("", encoding="utf-8")
        (tmp_path / f"crates/clean/{domain}").mkdir(parents=True)
    assert domains(tmp_path) == ("alpha", "beta")
    for arguments, passed in (
        (("--owners",), ("alpha", "beta")),
        (("--owners", "beta"), ("beta",)),
    ):
        done = vector_command(tmp_path, *arguments)
        assert done.returncode == 0
        assert all(domain in done.stdout for domain in passed)
        assert ("alpha" in done.stdout) == ("alpha" in passed)
    _ = cargo_for(
        tmp_path, crate="beta", vector_file=path, binary=tmp_path / "unused"
    )
    complete = vector_command(tmp_path)
    assert complete.returncode == 2
    assert "alpha" in complete.stderr
    selected = vector_command(tmp_path, "beta")
    assert selected.returncode == 2
    assert "alpha" not in selected.stderr


def test_missing_names_each_parameter_entry_no_vector_adjusts_and_fails(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    vectors = (FIXTURES / "scenarios/vectors/demo.toml").read_text()
    _ = demo(tmp_path, vectors, None)
    spec = tmp_path / "docs/behaviours/game/demo.md"
    _ = spec.write_text(
        """\
### Fixed
- switch: none.
### Inline
- switch: parameter (the step).
### Table
- switch: **Parameter**, the margin (params).
### Missing
- switch: Parameter.
### EmptyInline
- switch: Parameter.
### EmptyTable
- switch: Parameter.
""",
        encoding="utf-8",
    )
    status = adjusted_vectors_run.run(
        FrozenList("--missing", "demo"), root=tmp_path
    )
    assert status == 1
    assert capsys.readouterr().out.splitlines() == [
        "adjusted: demo: Missing has no adjusted vector",
        "adjusted: demo: EmptyInline has no adjusted vector",
        "adjusted: demo: EmptyTable has no adjusted vector",
        "adjusted: demo: 2 of 5 Parameter entries have an adjusted vector",
    ]


def test_a_toml_error_in_the_owners_or_the_vectors_is_a_refusal(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    owners = "tools/cleanroom/adjusted_rule_owners/demo.toml"
    valid = FrozenOrderedDict.of({
        "docs/behaviours/game/demo.md": SPEC,
        "scenarios/vectors/demo.toml": vector(
            'id = "step"\nentries = ["Step"]\nrules = { step = 3 }\nbefore = 2\nafter = 5\n'
        ),
        owners: '[owners]\nstep = ["Step"]\n',
    })
    for case, broken in enumerate((
        None,
        owners,
        "scenarios/vectors/demo.toml",
    )):
        root = tmp_path / str(case)
        for name, text in valid.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            _ = (root / name).write_text(text, encoding="utf-8", newline="\n")
        if broken is not None:
            _ = (root / broken).write_text(
                "[owners\n", encoding="utf-8", newline="\n"
            )
        status = adjusted_vectors_run.run(
            FrozenList("--owners", "demo"), root=root
        )
        errors = capsys.readouterr().err
        assert status == (2 if broken is not None else 0), errors
        assert bool(errors) == (broken is not None)
        assert not errors or errors.startswith("adjusted_vectors_run: ")
