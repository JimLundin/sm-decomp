import json
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenOrderedDict

from sm_tools.lane.shell.played_selection import played_jobs
from sm_tools.shell import process
from sm_tools.shell.engine_runner import Selection, run_selection
from tests.receipts import saved_receipt
lazy from sm_tools.core.engine_runner import Receipt

TEST = "replay::played::tests::reviewed_runs_hold"
PASS = (
    f"test {TEST} ... ok\n"
    "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.01s\n"
)
EMPTY = "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s\n"
FAIL = (
    f"test {TEST} ... FAILED\n"
    "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.01s\n"
)


@pytest.mark.parametrize(
    "scenario",
    [(0, PASS, "passed"), (0, EMPTY, "incomplete"), (101, FAIL, "failed")],
)
def test_reviewed_selection_requires_the_exact_test_to_finish(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    scenario: tuple[int, str, str],
) -> None:
    status, harness, outcome = scenario
    binary = tmp_path / "libtest"
    _ = binary.write_text(
        "\n".join((
            "#!/bin/sh",
            f'[ "$1" = "{TEST}" ] && [ "$2" = --exact ] && [ "$3" = --ignored ] && [ "$6" = --nocapture ] || exit 7',
            '[ "$SM_PLAYED" = "row-a row-b/1-3" ] || exit 8',
            '[ "$PWD" = "$CHECKOUT/crates/verify" ] || exit 9',
            'printf "%s\\n" "PLAYED row-a/0-5 held=4 reviewed held=4 HOLDS"',
            f"printf '%s' '{harness}'",
            f"exit {status}",
        )),
        encoding="utf-8",
    )
    binary.chmod(0o755)
    receipt = run(
        tmp_path, monkeypatch, binary, ("row-a", "row-b/1-3"), diagnostic=False
    )
    assert (
        "PLAYED row-a/0-5 held=4 reviewed held=4 HOLDS"
        in capsys.readouterr().out
    )
    assert receipt.passed == (outcome == "passed")
    (job,) = receipt.jobs
    assert job.outcome == outcome
    assert job.name == "reviewed"


def test_diagnostic_range_uses_the_native_binary_and_its_own_job(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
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
        monkeypatch,
        binary,
        ("row-a/0-344", "row-a/6-344"),
        diagnostic=True,
    )
    assert (
        "PLAYED_ALONE row=row-a start=6 held=113 stop=End"
        in capsys.readouterr().out
    )
    assert receipt.passed
    assert [job.name for job in receipt.jobs] == [
        "diagnostic row-a/0-344",
        "diagnostic row-a/6-344",
    ]
    assert len(receipt.builds) == 1


def run(
    root: Path,
    monkeypatch: pytest.MonkeyPatch,
    binary: Path,
    selectors: Sequence[str],
    *,
    diagnostic: bool,
) -> Receipt:
    verify = root / "crates/verify"
    verify.mkdir(parents=True)
    package = f"path+{verify.as_uri()}#verify@1"
    environment = {
        "CHECKOUT": str(root),
        "SM_CACHE": "cache",
        "SM_ROM": "rom",
        "SM_LOCK": "lock",
    }

    def cargo(
        command: Sequence[str],
        *,
        cwd: Path,
        environment: Mapping[str, str] | None = None,
    ) -> process.Finished:
        assert cwd == root
        _, verb, *_ = command
        if verb == "metadata":
            metadata = {
                "packages": [
                    {"id": package, "manifest_path": str(verify / "Cargo.toml")}
                ]
            }
            return process.Finished(
                status=0, stdout=json.dumps(metadata).encode(), stderr=b""
            )
        assert environment is not None
        assert verb == ("build" if diagnostic else "test")
        assert ("--bin" if diagnostic else "--lib") in command
        artifact = {
            "reason": "compiler-artifact",
            "package_id": package,
            "target": {
                "name": "replay" if diagnostic else "verify",
                "kind": ["bin" if diagnostic else "lib"],
            },
            "profile": {"test": not diagnostic},
            "executable": str(binary),
        }
        return process.Finished(
            status=0, stdout=json.dumps(artifact).encode(), stderr=b""
        )

    monkeypatch.setattr(process, "run", cargo)
    jobs = played_jobs(root, selectors, environment, diagnostic=diagnostic)
    logs: list[str] = []
    output = root / "receipt.toml"
    receipt = run_selection(
        Selection(
            revision="revision",
            name="played",
            inputs=FrozenOrderedDict(),
            jobs=jobs,
        ),
        output=output,
        log=logs.append,
        environment=environment,
    )
    assert saved_receipt(output).passed == receipt.passed
    return receipt
