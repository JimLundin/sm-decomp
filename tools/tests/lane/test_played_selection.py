from json import dumps
from typing import Final, final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
lazy from std.collections import ReadableSequence

from sm_tools.lane.shell.played_selection import played_jobs
from sm_tools.shell.engine_runner import Selection, run_selection
from tests.receipts import saved_receipt
from tests.test_engine_runner import artifact, cargo_calls, fake_cargo
lazy from sm_tools.core.engine_runner import Receipt

TEST: Final = "replay::played::tests::reviewed_runs_hold"
PASS: Final = (
    f"test {TEST} ... ok\n"
    "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.01s\n"
)
EMPTY: Final = "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s\n"
FAIL: Final = (
    f"test {TEST} ... FAILED\n"
    "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.01s\n"
)


@final
@record
class Scenario:
    status: int
    harness: str
    outcome: str


@pytest.mark.parametrize(
    "scenario",
    FrozenList((
        Scenario(status=0, harness=PASS, outcome="passed"),
        Scenario(status=0, harness=EMPTY, outcome="incomplete"),
        Scenario(status=101, harness=FAIL, outcome="failed"),
    )),
)
def test_reviewed_selection_requires_the_exact_test_to_finish(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    scenario: Scenario,
) -> None:
    binary = tmp_path / "libtest"
    _ = binary.write_text(
        "\n".join((
            "#!/bin/sh",
            f'[ "$1" = "{TEST}" ] && [ "$2" = --exact ] && [ "$3" = --ignored ] && [ "$6" = --nocapture ] || exit 7',
            '[ "$SM_PLAYED" = "row-a row-b/1-3" ] || exit 8',
            '[ "$PWD" = "$CHECKOUT/crates/verify" ] || exit 9',
            'printf "%s\n" "format = 1" > "$SM_PLAYED_RECEIPT"',
            'printf "%s\\n" "PLAYED row-a/0-5 held=4 reviewed held=4 HOLDS" >&2',
            f"printf '%s' '{scenario.harness}'",
            f"exit {scenario.status}",
        )),
        encoding="utf-8",
    )
    binary.chmod(0o755)
    receipt = run(tmp_path, binary, ("row-a", "row-b/1-3"), diagnostic=False)
    assert (
        "PLAYED row-a/0-5 held=4 reviewed held=4 HOLDS"
        in capsys.readouterr().out
    )
    assert receipt.passed == (scenario.outcome == "passed")
    (job,) = receipt.jobs
    assert job.outcome == scenario.outcome
    assert job.name == "reviewed"
    if scenario.outcome != "incomplete":
        assert len(job.receipts) == 1


def test_diagnostic_range_uses_the_native_binary_and_its_own_job(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    binary = tmp_path / "replay"
    _ = binary.write_text(
        """#!/bin/sh
case "$*" in
  played" "row-a" "[06]" "344" "--cache" "cache" "--rom" "rom" "--lock" "lock) ;;
  *) exit 8 ;;
esac
printf "%s\\n" "PLAYED_ALONE row=row-a start=$3 held=113 stop=End"
""",
        encoding="utf-8",
    )
    binary.chmod(0o755)
    receipt = run(
        tmp_path,
        binary,
        ("row-a/0-344", "row-a/6-344"),
        diagnostic=True,
    )
    assert (
        "PLAYED_ALONE row=row-a start=6 held=113 stop=End"
        in capsys.readouterr().out
    )
    assert receipt.passed
    assert FrozenList(job.name for job in receipt.jobs) == (
        "diagnostic row-a/0-344",
        "diagnostic row-a/6-344",
    )
    assert len(receipt.builds) == 1


def run(
    root: Path,
    binary: Path,
    selectors: ReadableSequence[str],
    *,
    diagnostic: bool,
) -> Receipt:
    verify = root / "crates/verify"
    verify.mkdir(parents=True)
    package = f"path+{verify.as_uri()}#verify@1"
    metadata = dumps(
        FrozenOrderedDict.of({
            "packages": FrozenList((
                FrozenOrderedDict.of({
                    "id": package,
                    "manifest_path": str(verify / "Cargo.toml"),
                }),
            )),
        }),
        default=dict,
    )
    built = artifact(
        package,
        "replay" if diagnostic else "verify",
        binary,
        test=not diagnostic,
        kind="bin" if diagnostic else "lib",
    )
    command = "build" if diagnostic else "test"
    target = "--bin" if diagnostic else "--lib"
    cargo = fake_cargo(
        root / "tools-bin",
        action=(
            'if sys.argv[1] == "metadata":\n'
            f"    print({metadata!r})\n"
            "    sys.exit(0)\n"
            f"assert sys.argv[1] == {command!r} and {target!r} in sys.argv\n"
            f"print({built!r})"
        ),
    )
    environment = FrozenOrderedDict.of({
        "CARGO": str(cargo),
        "CHECKOUT": str(root),
        "SM_CACHE": "cache",
        "SM_ROM": "rom",
        "SM_LOCK": "lock",
    })
    jobs = played_jobs(
        root,
        selectors=selectors,
        environment=environment,
        diagnostic=diagnostic,
    )
    output = root / "receipt.toml"
    receipt = run_selection(
        Selection(
            revision="revision",
            name="played",
            inputs=FrozenOrderedDict[str, str](),
            jobs=FrozenList(jobs),
        ),
        output=output,
        log=ignore,
        environment=environment,
    )
    assert FrozenList(
        verb for verb, *_ in (call.command for call in cargo_calls(cargo))
    ) == (
        "metadata",
        command,
    )
    assert saved_receipt(output).passed == receipt.passed
    return receipt


def ignore(_line: str) -> None:
    pass
