from dataclasses import replace
from json import dumps
from sys import executable
from typing import Final, final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.replay_data import INSTALLED, LOCK, PINS, stamp
from sm_tools.shell.application.engine_runner import Selection, run_selection
from sm_tools.shell.application.process import timed
from sm_tools.shell.application.repository.progress import MOVIE_PROGRESS
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.lane import played_selection
from sm_tools.shell.interfaces.lane.played_selection import played_jobs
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
GIT_IDENTITY: Final = (
    "-c",
    "user.name=Test",
    "-c",
    "user.email=test@example.com",
)


@final
@record
class Scenario:
    status: int
    harness: str
    outcome: str
    writes_receipt: bool = True


@pytest.mark.parametrize(
    "scenario",
    FrozenList((
        Scenario(status=0, harness=PASS, outcome="passed"),
        Scenario(
            status=0, harness=PASS, outcome="incomplete", writes_receipt=False
        ),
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
            'printf "%s\n" "format = 1" > "$SM_PLAYED_RECEIPT"'
            if scenario.writes_receipt
            else "",
            'printf "%s\\n" "PLAYED row-a/0-5 held=4 reviewed held=4 HOLDS" >&2',
            f"printf '%s' '{scenario.harness}'",
            f"exit {scenario.status}",
        )),
        encoding="utf-8",
    )
    binary.chmod(0o755)
    receipt = run(
        tmp_path, binary, FrozenList(("row-a", "row-b/1-3")), diagnostic=False
    )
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
    else:
        assert not job.receipts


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
        FrozenList(("row-a/0-344", "row-a/6-344")),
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


@final
@record
class ReviewedRun:
    root: Path
    output: Path
    environment: FrozenOrderedDict[str, str]

    def start(self) -> int:
        receipt = played_selection.play(
            self.root,
            played_selection.Arguments(),
            environment=self.environment,
        )
        return played_selection.exit_status(receipt, diagnostic=False)


def git_output(root: Path, *arguments: str) -> str:
    result = git(str(root), *arguments)
    result.check_returncode()
    return result.stdout.strip()


def reviewed_run(
    tmp_path: Path,
    *,
    during_test: str = "",
    during_metadata: str = "",
) -> ReviewedRun:
    root = tmp_path / "checkout"
    root.mkdir()
    for name, contents in FrozenOrderedDict.of({
        MOVIE_PROGRESS: 'movie = "trial"\nrun = []\nstretch = []\n',
        LOCK: 'format = 2\n[[row]]\nid = "trial-power"\nstart = "power-on"\n',
    }).items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(contents, encoding="utf-8")
    _ = git_output(root, "init", "-q")
    _ = git_output(root, "add", ".")
    _ = git_output(
        root, *GIT_IDENTITY, "commit", "-qm", "Setup", "--no-gpg-sign"
    )
    install = tmp_path / "install"
    (install / "cache").mkdir(parents=True)
    (install / "native").mkdir()
    _ = (install / "sm.smc").write_bytes(b"test input")
    _ = (install / INSTALLED).write_text(stamp(PINS), encoding="utf-8")
    binary = tmp_path / "libtest"
    _ = binary.write_text(
        "\n".join((
            "#!/bin/sh",
            "set -eu",
            during_test,
            'printf "%s\\n" "format = 1" "run = []" > "$SM_PLAYED_RECEIPT"',
            f"printf '%s' '{PASS}'",
        )),
        encoding="utf-8",
    )
    binary.chmod(0o755)
    output = tmp_path / "played.toml"
    cargo = selection_cargo(
        root,
        binary,
        directory=tmp_path / "tools-bin",
        diagnostic=False,
        metadata_action=during_metadata,
    )
    return ReviewedRun(
        root=root,
        output=output,
        environment=FrozenOrderedDict.of({
            "CARGO": str(cargo),
            "CARGO_TARGET_DIR": str(tmp_path / "target"),
            "CHECKOUT": str(root),
            "SM_AUDIO_NATIVE": "../install/native",
            "SM_CACHE": "../install/cache",
            "SM_ROM": "../install/sm.smc",
            "SM_LOCK": LOCK,
            "SM_RUN_RECEIPT": str(output),
        }),
    )


def test_reviewed_selection_binds_the_staged_tree_and_revision(
    tmp_path: Path,
) -> None:
    job = reviewed_run(
        tmp_path,
        during_test=(
            'test -r "$SM_ROM"\ntest -d "$SM_CACHE"\ntest -r "$SM_LOCK"'
        ),
    )
    _ = (job.root / MOVIE_PROGRESS).write_text(
        'movie = "staged"\nrun = []\nstretch = []\n', encoding="utf-8"
    )
    _ = git_output(job.root, "add", MOVIE_PROGRESS)
    revision = git_output(job.root, "rev-parse", "HEAD")
    tree = git_output(job.root, "write-tree")
    assert job.start() == 0
    receipt = saved_receipt(job.output)
    assert receipt.passed
    assert receipt.revision == revision
    assert receipt.inputs.get("tree") == tree
    assert receipt.inputs.get("movie") == "staged"


@pytest.mark.parametrize(
    ("name", "value"),
    FrozenList((
        ("SM_CACHE", "../install/other-cache"),
        ("SM_AUDIO_NATIVE", "../install/missing-native"),
        ("SM_LOCK", "../other-lock.toml"),
    )),
)
def test_reviewed_selection_withholds_binding_for_wrong_inputs(
    tmp_path: Path,
    name: str,
    value: str,
) -> None:
    job = reviewed_run(tmp_path)
    (tmp_path / "install/other-cache").mkdir()
    environment = job.environment | FrozenOrderedDict(((name, value),))
    assert replace(job, environment=environment).start() == 0
    receipt = saved_receipt(job.output)
    assert receipt.passed
    assert "tree" not in receipt.inputs
    assert "movie" not in receipt.inputs


def test_reviewed_selection_withholds_binding_for_a_missing_native_directory(
    tmp_path: Path,
) -> None:
    job = reviewed_run(tmp_path)
    (tmp_path / "install/native").rmdir()
    assert job.start() == 0
    receipt = saved_receipt(job.output)
    assert receipt.passed
    assert "tree" not in receipt.inputs
    assert "movie" not in receipt.inputs


@pytest.mark.parametrize("input_name", FrozenList((LOCK, MOVIE_PROGRESS)))
def test_reviewed_selection_requires_the_inputs_in_the_index(
    tmp_path: Path,
    input_name: str,
) -> None:
    job = reviewed_run(tmp_path)
    _ = (job.root / ".git/info/exclude").write_text(
        f"/{input_name}\n", encoding="utf-8"
    )
    _ = git_output(job.root, "rm", "--cached", "--", input_name)
    assert git_output(job.root, "status", "--porcelain=v1").startswith("D  ")
    assert job.start() == 0
    receipt = saved_receipt(job.output)
    assert receipt.passed
    assert "tree" not in receipt.inputs
    assert "movie" not in receipt.inputs


def test_reviewed_selection_withholds_binding_for_an_invalid_lock(
    tmp_path: Path,
) -> None:
    job = reviewed_run(tmp_path)
    _ = (job.root / LOCK).write_text("format = 1\n", encoding="utf-8")
    _ = git_output(job.root, "add", "--", LOCK)
    assert job.start() == 0
    receipt = saved_receipt(job.output)
    assert receipt.passed
    assert "tree" not in receipt.inputs
    assert "movie" not in receipt.inputs


def test_reviewed_selection_rejects_a_revision_change_before_the_test(
    tmp_path: Path,
) -> None:
    job = reviewed_run(
        tmp_path,
        during_metadata=(
            "    import subprocess\n"
            "    subprocess.run("
            f'("git", *{GIT_IDENTITY!r}, "commit", "-qm", "Move HEAD", '
            '"--allow-empty", "--no-gpg-sign"), check=True)'
        ),
    )
    revision = git_output(job.root, "rev-parse", "HEAD")
    assert job.start() == 4
    assert git_output(job.root, "rev-parse", "HEAD") != revision
    receipt = saved_receipt(job.output)
    assert receipt.revision == revision
    assert not receipt.passed
    (result,) = receipt.job
    assert result.outcome == "incomplete"
    assert not result.receipts


def test_reviewed_selection_rejects_a_tree_change_from_the_test(
    tmp_path: Path,
) -> None:
    job = reviewed_run(
        tmp_path,
        during_test=(
            f'printf "\\n" >> "$CHECKOUT/{MOVIE_PROGRESS}"\n'
            f'git -C "$CHECKOUT" add -- "{MOVIE_PROGRESS}"'
        ),
    )
    tree = git_output(job.root, "write-tree")
    assert job.start() == 4
    assert git_output(job.root, "write-tree") != tree
    receipt = saved_receipt(job.output)
    assert receipt.inputs.get("tree") == tree
    assert not receipt.passed
    (result,) = receipt.job
    assert result.outcome == "incomplete"
    assert len(result.receipts) == 1


def test_an_interrupted_review_preserves_the_previous_receipt(
    tmp_path: Path,
) -> None:
    job = reviewed_run(
        tmp_path,
        during_test=(
            'if [ -n "${INTERRUPT:-}" ]; then\n'
            '    printf partial > "$SM_PLAYED_RECEIPT"\n'
            '    kill -INT "$PPID"\n'
            "    exec sleep 15\n"
            "fi"
        ),
    )
    assert job.start() == 0
    previous = job.output.read_bytes()
    details = job.output.with_name(f"{job.output.name}.details")
    published = FrozenList(details.iterdir())
    command = """
from sm_tools.shell.interfaces.lane.played_selection import run
try:
    run(())
except KeyboardInterrupt:
    print("interrupted")
"""
    result = timed(
        executable,
        "-c",
        command,
        cwd=job.root,
        env=job.environment | FrozenOrderedDict.of({"INTERRUPT": "yes"}),
        timeout=10,
    )
    assert result.returncode == 0, result.stderr
    assert "interrupted" in result.stdout
    assert job.output.read_bytes() == previous
    assert FrozenList(details.iterdir()) == published


def run(
    root: Path,
    binary: Path,
    selectors: OrderedSequence[str],
    *,
    diagnostic: bool,
) -> Receipt:
    cargo = selection_cargo(
        root, binary, directory=root / "tools-bin", diagnostic=diagnostic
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
    selection = Selection(
        revision="revision",
        name="played",
        inputs=FrozenOrderedDict[str, str](),
        jobs=FrozenList(jobs),
    )
    receipt = run_selection(
        selection,
        output=output,
        log=ignore,
        environment=environment,
    )
    assert FrozenList(
        verb for verb, *_ in (call.command for call in cargo_calls(cargo))
    ) == (
        "metadata",
        "build" if diagnostic else "test",
    )
    assert saved_receipt(output).passed == receipt.passed
    return receipt


def selection_cargo(
    root: Path,
    binary: Path,
    *,
    directory: Path,
    diagnostic: bool,
    metadata_action: str = "",
) -> Path:
    verify = root / "crates/verify"
    verify.mkdir(parents=True)
    package = f"path+{verify.as_uri()}#verify@1"
    metadata = dumps(
        FrozenOrderedDict.of({
            "packages": FrozenList((
                FrozenOrderedDict.of({
                    "id": package,
                    "name": "verify",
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
    return fake_cargo(
        directory,
        action=(
            'if sys.argv[1] == "metadata":\n'
            f"{metadata_action}\n"
            f"    print({metadata!r})\n"
            "    sys.exit(0)\n"
            f"assert sys.argv[1] == {command!r} and {target!r} in sys.argv\n"
            f"print({built!r})"
        ),
    )


def ignore(_line: str) -> None:
    pass
