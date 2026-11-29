import fcntl
import os
import re
import signal
import sys
from dataclasses import dataclass
from pathlib import Path
lazy from collections.abc import Mapping

import pytest
from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.proof import from_toml
from sm_tools.ci.core.replay_data import INSTALLED, PINS, Pins, stamp
from sm_tools.lane.core.gate import REPLAY_INPUTS
from sm_tools.lane.shell.gate import WITNESS, run
from sm_tools.shell.process import git_out

FAKE_PYTHON = """import os, pathlib, signal, sys, time
pathlib.Path({ran!r}, "{name}").write_text(" ".join(sys.argv[1:]))
if os.environ.get("GATE_TEST_STOP_{name}"):
    os.kill(os.getppid(), signal.SIGTERM)
    time.sleep(20)
print(os.environ.get("GATE_TEST_OUT_{name}", ""))
sys.exit(int(os.environ.get("GATE_TEST_STATUS_{name}", "0")))
"""
FAKE_ADJUSTED = """import os, pathlib, sys
name = "adjusted" if sys.argv[1:2] == ["--missing"] else "owners"
pathlib.Path({ran!r}, name).write_text(" ".join(sys.argv[1:]) + "\\n")
if name == "adjusted":
    print(f"adjusted: {{sys.argv[2]}}: Entry has no adjusted vector")
    sys.exit(1)
print(os.environ.get("GATE_TEST_OUT_owners", ""))
sys.exit(int(os.environ.get("GATE_TEST_STATUS_owners", "0")))
"""
FAKE_TOOL = f"""#!{sys.executable}
import os, pathlib, signal, sys, time
arguments = " ".join(sys.argv[1:])
name = next((check for word, check in (("crate-rules", "crate_rules"), ("cleanroom", "clean_room"),
                                       ("doc-links", "doc_links"), ("nextest", "nextest"),
                                       ("copies", "copies"), ("literals", "literals"),
                                       ("fmt", "fmt"), ("clippy", "clippy"), ("report", "readme"),
                                       ("build", "tools_build")) if word in sys.argv[1:]),
            "{{name}}")
pathlib.Path({{ran!r}}, name).write_text(arguments)
if "SM_VECTOR_FILE" in os.environ:
    pathlib.Path({{ran!r}}, "inherited").write_text(name)
if os.environ.get("GATE_TEST_OUT_" + name):
    print(os.environ["GATE_TEST_OUT_" + name], flush=True)
if os.environ.get("GATE_TEST_SIGNAL_" + name):
    os.kill(os.getpid(), int(os.environ["GATE_TEST_SIGNAL_" + name]))
if os.environ.get("GATE_TEST_STOP_" + name):
    pathlib.Path({{ran!r}}, "stopping").write_text(str(os.getpid()))
    pathlib.Path({{ran!r}}, "pidfile").write_text(pathlib.Path(".git/gate.pid").read_text())
    os.kill(os.getppid(), signal.SIGTERM)
    time.sleep(20)
sys.exit(int(os.environ.get("GATE_TEST_STATUS_" + name, "0")))
"""
CARGO_INCLUDES = FrozenList((
    'include = [{ path = "more.toml" }]',
    '"include" = ["more.toml"]',
    "'include' = [\"more.toml\"]",
    '[[include]]\npath = "more.toml"',
))
FIXTURE = FrozenList((
    "-c",
    "user.name=fixture",
    "-c",
    "user.email=fixture@invalid",
))
GATE_OK = re.compile(r"(?m)^GATE OK ")
NO_ARGUMENTS = FrozenList[str]()
DENY_SKIPPED = re.compile(r"(?m)^DENY SKIPPED: ")
HARD_TABS = "hard_tabs = true\n"
BUILD = "[build]\n"
RULES = FrozenList(
    sorted((
        "fmt",
        "deny",
        "crate_rules",
        "copies",
        "literals",
        "clean_room",
        "doc_links",
        "readme",
        "prereview",
    ))
)
RUST = FrozenList(("clippy", "nextest"))
PYTHON = FrozenList(("python_standard", "tools_build", "run_tests"))
UNTRACKED_HIDDEN = FrozenOrderedDict({
    "GIT_CONFIG_COUNT": "1",
    "GIT_CONFIG_KEY_0": "status.showUntrackedFiles",
    "GIT_CONFIG_VALUE_0": "no",
})


@dataclass(frozen=True, slots=True)
class Gate:
    scratch: Path
    monkeypatch: pytest.MonkeyPatch
    capsys: pytest.CaptureFixture[str]

    @property
    def repo(self) -> Path:
        return self.scratch / "repo"

    @property
    def bin(self) -> Path:
        return self.scratch / "bin"

    @property
    def ran(self) -> Path:
        return self.scratch / "ran"

    def fake(self, name: str, path: Path) -> None:
        _ = path.write_text(
            FAKE_TOOL.format(name=name, ran=str(self.ran)), encoding="utf-8"
        )
        path.chmod(0o755)

    def git(self, *arguments: str) -> str:
        return git_out(*arguments, cwd=self.repo).strip()

    def commit(self, message: str, *paths: str) -> None:
        if paths:
            _ = self.git("add", *paths)
        _ = self.git(*FIXTURE, "commit", "-q", "--allow-empty", "-m", message)

    def gate(
        self,
        environment: Mapping[str, str] | None = None,
        arguments: FrozenList[str] = NO_ARGUMENTS,
    ) -> tuple[int, str]:
        for record in self.ran.iterdir():
            record.unlink()
        settings = {
            "SM_RUST_BIN": str(self.bin),
            "SM_GATE_PASSED": str(self.scratch / "passed"),
            "CARGO_HOME": str(self.scratch / "no-cargo-home"),
            "SM_GATE_BASE": "HEAD",
            "SM_GATE_FRESH": "",
            "STANDARDS": str(self.scratch / "standards"),
            "TEMP": str(self.scratch),
        }
        with self.monkeypatch.context() as patched:
            patched.setenv("PATH", str(self.bin), prepend=os.pathsep)
            patched.setattr(sys, "executable", str(self.bin / "python"))
            for name in REPLAY_INPUTS:
                patched.delenv(name, raising=False)
            for name, value in (settings | dict(environment or {})).items():
                patched.setenv(name, value)
            patched.chdir(self.repo)
            status = run(arguments)
        captured = self.capsys.readouterr()
        return status, captured.out + captured.err

    def ran_checks(self) -> FrozenList[str]:
        return FrozenList(sorted(record.name for record in self.ran.iterdir()))

    def passes(self, environment: Mapping[str, str] | None = None) -> str:
        status, out = self.gate(environment)
        assert status == 0, out
        assert GATE_OK.search(out)
        return out

    def reuses(self, environment: Mapping[str, str] | None = None) -> bool:
        return "GATE REUSED: " in self.passes(environment)

    def settled(self, environment: Mapping[str, str] | None = None) -> None:
        assert self.reuses(environment) or self.reuses(environment), (
            "a second gate with the same settings reused nothing"
        )


@pytest.fixture
def fixture(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> Gate:
    made = Gate(tmp_path, monkeypatch, capsys)
    for path in (
        made.repo / "tools/cleanroom",
        made.repo / "scenarios",
        made.bin,
        made.ran,
        made.scratch / "standards/python",
    ):
        path.mkdir(parents=True)
    _ = (made.repo / ".gitignore").write_text("__pycache__/\n")
    _ = (made.repo / "rust-toolchain.toml").write_text('channel = "0.0.0"\n')
    _ = (made.repo / "scenarios/demo.toml").write_text("Invented vectors.\n")
    made.fake("cargo", made.bin / "cargo")
    made.fake("deny", made.bin / "cargo-deny")
    for name, path in (
        ("prereview", made.bin / "prereview"),
        ("run_tests", made.bin / "run-tests"),
        ("python_standard", made.scratch / "standards/python/check.sh"),
    ):
        _ = path.write_text(
            f"#!{sys.executable}\n"
            + FAKE_PYTHON.format(ran=str(made.ran), name=name)
        )
        path.chmod(0o755)
    faults = made.bin / "check-mutants"
    _ = faults.write_text(
        f"#!{sys.executable}\n"
        + FAKE_PYTHON.format(ran=str(made.ran), name="faults")
    )
    faults.chmod(0o755)
    adjusted = made.bin / "adjusted-vectors-run"
    _ = adjusted.write_text(
        f"#!{sys.executable}\n" + FAKE_ADJUSTED.format(ran=str(made.ran))
    )
    adjusted.chmod(0o755)
    _ = made.git("init", "-q", "-b", "lane/test")
    made.commit("Invented tree", "-A")
    return made


def test_an_unresolved_base_stops_before_any_check(fixture: Gate) -> None:
    status, out = fixture.gate({"SM_GATE_BASE": "no-such-base"})
    assert status == 2, out
    assert fixture.ran_checks() == ()


def test_a_clean_branch_passes_and_its_tree_reuses_the_pass(
    fixture: Gate,
) -> None:
    _ = fixture.passes()
    assert fixture.ran_checks() == RULES
    fixture.commit("Same tree")
    out = fixture.passes()
    assert "GATE REUSED: " in out
    head = fixture.git("rev-parse", "--short", "HEAD")
    assert re.search(rf"(?m)^GATE OK {head} ", out)
    assert fixture.ran_checks() == ("prereview",)
    _ = fixture.passes({"SM_GATE_FRESH": "1"})
    assert fixture.ran_checks() == RULES


def test_the_copy_and_literal_checks_read_the_gate_base(fixture: Gate) -> None:
    fixture.commit("Second")
    _ = fixture.passes({"SM_GATE_BASE": "HEAD~1"})
    for check in ("copies", "literals"):
        recorded = (fixture.ran / check).read_text(encoding="utf-8")
        assert recorded == f"checks {check} HEAD~1"


def test_a_reused_pass_still_runs_the_review_findings(fixture: Gate) -> None:
    fixture.settled()
    fixture.commit("Same tree, a message the review findings refuse")
    status, out = fixture.gate({
        "GATE_TEST_STATUS_prereview": "1",
        "GATE_TEST_OUT_prereview": "invented dash finding",
    })
    assert status == 1, out
    assert "PREREVIEW FAIL (exit 1)" in out.splitlines()
    assert "invented dash finding" in out.splitlines()
    assert "GATE REUSED: " not in out
    assert fixture.ran_checks() == ("prereview",)


def test_no_check_inherits_a_vector_file(fixture: Gate) -> None:
    (fixture.repo / "crates").mkdir()
    _ = (fixture.repo / "crates/lib.rs").write_text("Invented source.\n")
    _ = fixture.passes({"SM_VECTOR_FILE": str(fixture.scratch / "stale.toml")})
    assert "nextest" in fixture.ran_checks()
    assert "inherited" not in fixture.ran_checks()


def test_other_compiler_flags_run_again(fixture: Gate) -> None:
    fixture.settled()
    assert not fixture.reuses({"RUSTFLAGS": "--cap-lints=allow"})


def without_deny(fixture: Gate) -> str:
    _ = (fixture.bin / "cargo-deny").rename(fixture.bin / "no-cargo-deny")
    entries = (
        entry
        for entry in os.get_exec_path()
        if entry and not Path(entry, "cargo-deny").exists()
    )
    return ":".join((str(fixture.bin), *entries))


def test_a_missing_cargo_deny_runs_again_and_says_deny_was_skipped(
    fixture: Gate,
) -> None:
    fixture.settled()
    path = without_deny(fixture)
    assert not fixture.reuses({"PATH": path})
    out = fixture.passes({"PATH": path})
    assert "GATE REUSED: " in out
    assert DENY_SKIPPED.search(out)


def test_a_skip_worktree_file_turns_reuse_off(fixture: Gate) -> None:
    fixture.settled()
    _ = fixture.git("update-index", "--skip-worktree", "scenarios/demo.toml")
    assert not fixture.reuses()
    assert not fixture.reuses()


def test_what_the_checks_run_with_is_part_of_the_key(fixture: Gate) -> None:
    fixture.settled()
    _ = (fixture.scratch / "rustfmt.toml").write_text(HARD_TABS)
    assert not fixture.reuses(), "a gate under a rustfmt.toml reused a pass"
    (fixture.scratch / "rustfmt.toml").unlink()
    fixture.settled()
    assert not fixture.reuses({"CLEANROOM_PY": "/elsewhere/python"})


def test_a_cargo_configuration_outside_the_tree_runs_again(
    fixture: Gate,
) -> None:
    fixture.settled()
    cargo = fixture.scratch / ".cargo"
    cargo.mkdir()
    _ = (cargo / "config.toml").write_text(BUILD)
    assert not fixture.reuses(), (
        "a gate under a parent .cargo/config.toml reused a pass"
    )
    for include in CARGO_INCLUDES:
        _ = (cargo / "config.toml").write_text(include + "\n")
        assert not fixture.reuses(), f"{include} reused a pass"
        assert not fixture.reuses(), f"{include} reused a pass the second time"
    (cargo / "config.toml").unlink()
    cargo.rmdir()
    fixture.settled()
    (fixture.scratch / "no-cargo-home").mkdir()
    _ = (fixture.scratch / "no-cargo-home/config.toml").write_text(BUILD)
    assert not fixture.reuses(), (
        "a gate with a CARGO_HOME configuration reused a pass"
    )


def test_rustfmt_configurations_outside_the_tree_run_again(
    fixture: Gate,
) -> None:
    homes = {
        "XDG_CONFIG_HOME": str(fixture.scratch / "xdg"),
        "HOME": str(fixture.scratch / "home"),
    }
    fixture.settled(homes)
    (fixture.scratch / "xdg/rustfmt").mkdir(parents=True)
    _ = (fixture.scratch / "xdg/rustfmt/.rustfmt.toml").write_text(HARD_TABS)
    assert not fixture.reuses(homes), (
        "rustfmt's user configuration reused a pass"
    )
    (fixture.scratch / "xdg/rustfmt/.rustfmt.toml").unlink()
    (fixture.scratch / "xdg/rustfmt").rmdir()
    fixture.settled(homes)
    (fixture.scratch / "home").mkdir()
    _ = (fixture.scratch / "home/rustfmt.toml").write_text(HARD_TABS)
    assert not fixture.reuses(homes), "a rustfmt.toml in the home reused a pass"
    (fixture.scratch / "home/rustfmt.toml").unlink()
    fixture.settled()
    (fixture.scratch / "rustfmt.toml").symlink_to("rustfmt.toml")
    assert not fixture.reuses(), (
        "a rustfmt.toml that is a link loop reused a pass"
    )


def test_a_cargo_configuration_above_temp_runs_again(fixture: Gate) -> None:
    elsewhere = fixture.scratch / "elsewhere"
    (elsewhere / "tmp").mkdir(parents=True)
    temp = {"TEMP": str(elsewhere / "tmp")}
    fixture.settled(temp)
    (elsewhere / ".cargo").mkdir()
    _ = (elsewhere / ".cargo/config.toml").write_text(BUILD)
    assert not fixture.reuses(temp)


def test_a_file_only_an_outside_ignore_rule_hides_turns_reuse_off(
    fixture: Gate,
) -> None:
    fixture.settled()
    _ = (fixture.repo / "rustfmt.toml").write_text(HARD_TABS)
    _ = (fixture.scratch / "excludes").write_text("rustfmt.toml\n")
    excluded = {
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": "core.excludesFile",
        "GIT_CONFIG_VALUE_0": str(fixture.scratch / "excludes"),
    }
    assert not (fixture.reuses(excluded))
    assert not (fixture.reuses(excluded))


def test_a_failed_gate_is_not_reused(fixture: Gate) -> None:
    _ = (fixture.repo / "scenarios/rules.toml").write_text(
        "Invented crate rules.\n"
    )
    fixture.commit("Changed tree", "-A")
    status, out = fixture.gate({"GATE_TEST_STATUS_crate_rules": "1"})
    assert status != 0, out
    assert not fixture.reuses()
    assert "crate_rules" in fixture.ran_checks()


def test_an_untracked_subject_file_runs_its_check(fixture: Gate) -> None:
    (fixture.repo / "scenarios/new").mkdir()
    _ = (fixture.repo / "scenarios/new/demo.toml").write_text(
        "Invented untracked vectors.\n"
    )
    _ = fixture.passes(UNTRACKED_HIDDEN)
    assert "nextest" in fixture.ran_checks()


def test_the_tools_run_from_the_gates_environment_and_a_missing_one_fails(
    fixture: Gate,
) -> None:
    _ = (fixture.repo / "tools/mutants.toml").write_text("Invented faults.\n")
    fixture.commit("Changed faults", "-A")
    _ = fixture.passes({"PATH": os.defpath, "SM_GATE_BASE": "HEAD~1"})
    assert "faults" in fixture.ran_checks()
    (fixture.bin / "check-mutants").unlink()
    status, out = fixture.gate({"SM_GATE_BASE": "HEAD~1"})
    assert status == 1, out
    assert "FAULTS FAIL: check-mutants build (not run)" in out.splitlines()
    assert out.splitlines()[-1] == "GATE FAILED lane/test"


def test_the_catalogue_the_fault_validation_reads_runs_it(
    fixture: Gate,
) -> None:
    for path in ("docs/architecture/domains.toml", "docs/behaviours/demo.md"):
        (fixture.repo / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (fixture.repo / path).write_text("Invented catalogue.\n")
        fixture.commit(f"Changed {path}", path)
        _ = fixture.passes({"SM_GATE_BASE": "HEAD~1"})
        assert "faults" in fixture.ran_checks(), path


def test_a_change_the_faults_patch_builds_them_and_a_catalogue_validates(
    fixture: Gate,
) -> None:
    for path, command in (
        ("docs/behaviours/demo.md", "validate"),
        ("crates/game/src/lib.rs", "build"),
        ("crates/clean/demo/src/lib.rs", "build"),
        ("Cargo.lock", "build"),
        ("tools/mutants.toml", "build"),
    ):
        (fixture.repo / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (fixture.repo / path).write_text("Invented change.\n")
        fixture.commit(f"Changed {path}", path)
        out = fixture.passes({"SM_GATE_BASE": "HEAD~1"})
        faults = (fixture.ran / "faults").read_text(encoding="utf-8")
        assert faults == command, path
        skipped = "FAULT BUILD SKIPPED: no change to its paths since HEAD~1"
        assert (skipped in out.splitlines()) == (command == "validate"), path


def test_the_app_alone_leaves_the_faults_out(fixture: Gate) -> None:
    (fixture.repo / "crates/app").mkdir(parents=True)
    _ = (fixture.repo / "crates/app/lib.rs").write_text("Invented app.\n")
    fixture.commit("Changed the app", "-A")
    out = fixture.passes({"SM_GATE_BASE": "HEAD~1"})
    assert "faults" not in fixture.ran_checks()
    assert "FAULTS SKIPPED: no change to its paths since HEAD~1" in out


def test_a_fault_that_does_not_compile_is_named(fixture: Gate) -> None:
    (fixture.repo / "crates/game").mkdir(parents=True)
    _ = (fixture.repo / "crates/game/lib.rs").write_text("Invented game.\n")
    fixture.commit("Changed the game", "-A")
    named = (
        "fault invented-fault does not compile: no field `auto_read`"
        " (crates/game/src/production/landing.rs:12)"
    )
    status, out = fixture.gate({
        "SM_GATE_BASE": "HEAD~1",
        "GATE_TEST_STATUS_faults": "1",
        "GATE_TEST_OUT_faults": f"TIMING compilation seconds=1.0\n{named}",
    })
    assert status == 1, out
    lines = out.splitlines()
    assert "FAULTS FAIL: check-mutants build (exit 1)" in lines
    assert named in lines
    assert "TIMING compilation seconds=1.0" not in lines


def test_a_failing_check_shows_its_log(fixture: Gate) -> None:
    (fixture.repo / "scenarios/new").mkdir()
    _ = (fixture.repo / "scenarios/new/demo.toml").write_text(
        "Invented untracked vectors.\n"
    )
    owners = fixture.repo / "tools/cleanroom/adjusted_rule_owners"
    owners.mkdir()
    _ = (owners / "demo.toml").write_text("Invented owners.\n")
    status, out = fixture.gate({
        "GATE_TEST_STATUS_nextest": "1",
        "GATE_TEST_OUT_nextest": "        FAIL [   0.005s] invented::test",
        "GATE_TEST_STATUS_owners": "1",
        "GATE_TEST_OUT_owners": "invented decode error",
    })
    assert status != 0, out
    assert "WORKSPACE TESTS FAIL (exit 1)" in out.splitlines()
    assert "        FAIL [   0.005s] invented::test" in out.splitlines()
    assert "invented decode error" in out.splitlines()


def test_a_failing_check_shows_its_finding_and_the_workspace_tests_run(
    fixture: Gate,
) -> None:
    (fixture.repo / "crates").mkdir()
    _ = (fixture.repo / "crates/lib.rs").write_text("Invented source.\n")
    status, out = fixture.gate({
        "GATE_TEST_STATUS_crate_rules": "3",
        "GATE_TEST_OUT_crate_rules": "rule 5: invented hit",
    })
    assert status == 1, out
    assert out.splitlines()[:2] == [
        "CRATE RULES FAIL (exit 3)",
        "rule 5: invented hit",
    ]
    assert (fixture.ran / "nextest").read_text() == (
        "nextest run --locked --workspace --no-fail-fast"
    )


def test_the_clean_room_and_crate_rules_both_report_their_findings(
    fixture: Gate,
) -> None:
    status, out = fixture.gate({
        "GATE_TEST_STATUS_clean_room": "1",
        "GATE_TEST_OUT_clean_room": "invented clean-room hit",
        "GATE_TEST_STATUS_crate_rules": "1",
        "GATE_TEST_OUT_crate_rules": "rule 4: invented hit",
    })
    assert status == 1, out
    lines = out.splitlines()
    for failure, finding in (
        ("CLEAN ROOM FAIL (exit 1)", "invented clean-room hit"),
        ("CRATE RULES FAIL (exit 1)", "rule 4: invented hit"),
    ):
        assert lines[lines.index(failure) + 1] == finding


def test_a_changed_domain_gates_its_adjusted_vectors(fixture: Gate) -> None:
    (fixture.repo / "docs/behaviours").mkdir(parents=True)
    (fixture.repo / "scenarios/vectors").mkdir()
    for path in ("docs/behaviours/demo.md", "docs/behaviours/alone.md"):
        _ = (fixture.repo / path).write_text("Invented spec.\n")
    for path in (
        "scenarios/vectors/demo.toml",
        "scenarios/vectors/orphan.toml",
    ):
        _ = (fixture.repo / path).write_text("Invented vectors.\n")
    status, out = fixture.gate()
    assert status != 0, out
    assert (fixture.ran / "adjusted").read_text() == "--missing demo\n"
    assert "adjusted: demo: Entry has no adjusted vector" in out.splitlines()


def test_each_group_runs_ci_jobs_commands(fixture: Gate) -> None:
    for path, wanted in (
        ("docs/notes.md", RULES),
        ("tools/src/tool.py", (*RULES, *PYTHON)),
        ("crates/lib.rs", (*RULES, *RUST, *PYTHON, "faults")),
    ):
        (fixture.repo / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (fixture.repo / path).write_text("Invented change.\n")
        _ = fixture.passes()
        assert fixture.ran_checks() == tuple(sorted(wanted)), path
        (fixture.repo / path).unlink()


def test_the_python_tier_runs_on_the_tools_and_names_its_finding(
    fixture: Gate,
) -> None:
    (fixture.repo / "tools").mkdir(exist_ok=True)
    _ = (fixture.repo / "tools/tool.py").write_text("Invented tool.\n")
    status, out = fixture.gate({
        "GATE_TEST_STATUS_python_standard": "1",
        "GATE_TEST_OUT_python_standard": "format FAIL 1 file would be reformatted",
    })
    assert status == 1, out
    lines = out.splitlines()
    assert lines[lines.index("PYTHON STANDARD FAIL (exit 1)") + 1] == (
        "format FAIL 1 file would be reformatted"
    )


def test_a_missing_standards_checkout_fails_the_python_group(
    fixture: Gate,
) -> None:
    (fixture.repo / "tools").mkdir(exist_ok=True)
    _ = (fixture.repo / "tools/tool.py").write_text("Invented tool.\n")
    status, out = fixture.gate({"STANDARDS": str(fixture.scratch / "none")})
    assert status == 1, out
    assert out.splitlines()[0].startswith("GATE: no standards checkout at ")
    assert fixture.ran_checks() == ("prereview",)


def test_a_check_failing_without_output_names_its_status(fixture: Gate) -> None:
    status, out = fixture.gate({"GATE_TEST_STATUS_fmt": "1"})
    assert status == 1, out
    assert "FMT FAIL (exit 1, no output)" in out.splitlines()
    assert out.splitlines()[-1] == "GATE FAILED lane/test"


def test_a_killed_check_names_its_signal(fixture: Gate) -> None:
    status, out = fixture.gate({
        "GATE_TEST_OUT_literals": "invented last words",
        "GATE_TEST_SIGNAL_literals": str(signal.SIGKILL.value),
    })
    assert status == 1, out
    lines = out.splitlines()
    assert lines[lines.index("LITERALS FAIL (killed by SIGKILL)") + 1] == (
        "invented last words"
    )


def test_a_stopped_gate_kills_its_checks_and_names_them(fixture: Gate) -> None:
    status, out = fixture.gate({"GATE_TEST_STOP_fmt": "1"})
    assert status == 1, out
    lines = out.splitlines()
    assert "FMT FAIL (killed by SIGTERM, no output)" in lines
    assert lines[-2:] == [
        "GATE STOPPED by SIGTERM: it killed its running checks",
        "GATE FAILED lane/test",
    ]
    with pytest.raises(ProcessLookupError):
        os.kill(int((fixture.ran / "stopping").read_text()), 0)
    assert (fixture.ran / "pidfile").read_text() == f"{os.getpid()}\n"
    assert not (fixture.repo / ".git/gate.pid").read_text()


def test_a_second_gate_in_a_worktree_with_a_live_gate_refuses_to_start(
    fixture: Gate,
) -> None:
    with (fixture.repo / ".git/gate.pid").open("a+") as first:
        fcntl.flock(first, fcntl.LOCK_EX)
        status, out = fixture.gate()
    assert status == 1, out
    assert fixture.ran_checks() == ()
    _ = fixture.passes()


def test_a_stopped_prereview_stops_the_gate(fixture: Gate) -> None:
    status, out = fixture.gate({"GATE_TEST_STOP_prereview": "1"})
    assert status == 1, out
    assert out.splitlines() == [
        "GATE STOPPED by SIGTERM: it killed its running checks",
        "GATE FAILED lane/test",
    ]
    assert fixture.ran_checks() == ("prereview",)


def replay_environment(fixture: Gate) -> dict[str, str]:
    data = fixture.scratch / "replay-data"
    (data / "cache").mkdir(parents=True, exist_ok=True)
    _ = (data / INSTALLED).write_text(stamp(PINS), encoding="utf-8")
    return {"SM_CACHE": str(data / "cache")} | {
        name: str(data)
        for name in (
            "SM_ROM",
            "SM_AUDIO_NATIVE",
            "SM_SEARCH_PACKET",
            "SM_TOUCH_PACKET",
            "SM_CONNECTED_SOURCE",
            "SM_LOCK",
        )
    }


def full_gate(
    fixture: Gate, environment: Mapping[str, str] | None = None
) -> tuple[int, str]:
    return fixture.gate(environment, FrozenList(("--full",)))


@pytest.fixture
def engine_change(fixture: Gate) -> Gate:
    replay = fixture.bin / "replay"
    _ = replay.write_text(
        f"#!{sys.executable}\n"
        + FAKE_PYTHON.format(ran=str(fixture.ran), name="replay")
    )
    replay.chmod(0o755)
    (fixture.repo / "crates/game").mkdir(parents=True)
    _ = (fixture.repo / "crates/game/lib.rs").write_text("Invented source.\n")
    fixture.commit("An engine change", "-A")
    return fixture


def proof_file(out: str) -> Path:
    found = re.search(r"(?m)^PROOF (\S+)$", out)
    assert found, out
    return Path(found.group(1))


def test_a_full_gate_runs_every_started_job_and_writes_the_proof(
    engine_change: Gate,
) -> None:
    status, out = full_gate(
        engine_change,
        {"SM_GATE_BASE": "HEAD~1"} | replay_environment(engine_change),
    )
    assert status == 0, out
    lines = out.splitlines()
    assert lines[-2].startswith("PROOF ")
    assert lines[-1].startswith("GATE OK ")
    ran = engine_change.ran_checks()
    assert all(
        check in ran for check in ("replay", "faults", "nextest", "clippy")
    )
    proof = from_toml(proof_file(out).read_text(encoding="utf-8"))
    assert tuple(proof.jobs) == (
        "rules",
        "rust",
        "python",
        "engine-size",
        "replay",
        "faults",
    )
    assert proof.tree == engine_change.git("rev-parse", "HEAD^{tree}")
    assert proof.base == engine_change.git("rev-parse", "HEAD~1")
    assert "PROVED replay in " in out


def test_a_second_full_gate_reuses_the_proof(engine_change: Gate) -> None:
    settings = {"SM_GATE_BASE": "HEAD~1"} | replay_environment(engine_change)
    first, out = full_gate(engine_change, settings)
    assert first == 0, out
    again, out = full_gate(engine_change, settings)
    assert again == 0, out
    assert "GATE REUSED: " in out
    assert out.splitlines()[-2].startswith("PROOF ")
    assert engine_change.ran_checks() == ("prereview",)


def test_a_plain_gate_reuses_a_full_proof(engine_change: Gate) -> None:
    settings = {"SM_GATE_BASE": "HEAD~1"} | replay_environment(engine_change)
    status, out = full_gate(engine_change, settings)
    assert status == 0, out
    out = engine_change.passes(settings)
    assert "GATE REUSED: " in out
    assert engine_change.ran_checks() == ("prereview",)


def test_without_the_replay_data_the_full_gate_passes_and_proves_no_replay(
    engine_change: Gate,
) -> None:
    status, out = full_gate(engine_change, {"SM_GATE_BASE": "HEAD~1"})
    assert status == 0, out
    assert (
        "REPLAY NOT PROVED: SM_CACHE unset; CI will run replay and faults"
        in (out.splitlines())
    )
    assert "replay" not in engine_change.ran_checks()
    proof = from_toml(proof_file(out).read_text(encoding="utf-8"))
    assert "replay" not in proof.jobs
    assert "faults" not in proof.jobs


def test_a_proof_without_replay_is_not_reused_once_the_data_is_there(
    engine_change: Gate,
) -> None:
    status, out = full_gate(engine_change, {"SM_GATE_BASE": "HEAD~1"})
    assert status == 0, out
    settings = {"SM_GATE_BASE": "HEAD~1"} | replay_environment(engine_change)
    status, out = full_gate(engine_change, settings)
    assert status == 0, out
    assert "GATE REUSED: " not in out
    assert "replay" in engine_change.ran_checks()


def test_a_failing_replay_fails_the_full_gate_and_writes_no_proof(
    engine_change: Gate,
) -> None:
    status, out = full_gate(
        engine_change,
        {"SM_GATE_BASE": "HEAD~1", "GATE_TEST_STATUS_replay": "1"}
        | replay_environment(engine_change),
    )
    assert status == 1, out
    assert any(
        line.startswith("REPLAY FAIL: replay baseline (exit 1")
        for line in out.splitlines()
    )
    assert "PROOF " not in out
    assert not list((engine_change.scratch / "passed").glob("*.proof.toml"))


def test_an_uncommitted_change_writes_no_proof(engine_change: Gate) -> None:
    _ = (engine_change.repo / "crates/game/lib.rs").write_text("Edited.\n")
    status, out = full_gate(
        engine_change,
        {"SM_GATE_BASE": "HEAD~1"} | replay_environment(engine_change),
    )
    assert status == 0, out
    assert "PROOF " not in out


def test_a_full_gate_without_cargo_deny_refuses_and_proves_nothing(
    engine_change: Gate,
) -> None:
    settings = {
        "SM_GATE_BASE": "HEAD~1",
        "PATH": without_deny(engine_change),
    } | replay_environment(engine_change)
    _ = engine_change.passes(settings)
    status, out = full_gate(engine_change, settings)
    assert status == 1, out
    assert "GATE OK " not in out
    assert not re.search(r"(?m)^PROOF ", out)
    assert engine_change.ran_checks() == ()


def test_the_gate_takes_only_full_as_an_argument(fixture: Gate) -> None:
    with fixture.monkeypatch.context() as patched:
        patched.chdir(fixture.repo)
        assert run(("--other",)) == 2


def test_a_stale_replay_install_proves_no_replay(engine_change: Gate) -> None:
    settings = {"SM_GATE_BASE": "HEAD~1"} | replay_environment(engine_change)
    data = engine_change.scratch / "replay-data"
    stale = stamp(Pins(PINS.rom, "0" * 64))
    _ = (data / INSTALLED).write_text(stale, encoding="utf-8")
    status, out = full_gate(engine_change, settings)
    assert status == 0, out
    assert any(
        line.startswith("REPLAY NOT PROVED: replay data at ")
        for line in out.splitlines()
    )
    assert "replay" not in engine_change.ran_checks()


def test_the_full_gate_reads_the_witness_environment_file(
    engine_change: Gate,
) -> None:
    for name in REPLAY_INPUTS:
        engine_change.monkeypatch.setenv(name, "")
    witness = engine_change.scratch / WITNESS
    witness.parent.mkdir()
    lines = (
        f'{name} = "{value}"'
        for name, value in replay_environment(engine_change).items()
    )
    _ = witness.write_text("\n".join(lines), encoding="utf-8")
    status, out = full_gate(engine_change, {"SM_GATE_BASE": "HEAD~1"})
    assert status == 0, out
    assert "replay" in engine_change.ran_checks()
