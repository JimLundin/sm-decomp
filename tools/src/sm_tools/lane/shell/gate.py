import contextlib
import datetime as dt
import fcntl
import hashlib
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import tomllib
from concurrent.futures import Future, ThreadPoolExecutor, wait
from dataclasses import dataclass
from pathlib import Path
from typing import NoReturn
lazy from collections.abc import Sequence

from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.proof import Proof, ProofError, from_toml, to_toml
from sm_tools.ci.shell.replay_data import current
from sm_tools.lane.core.changes import groups
from sm_tools.lane.core.gate import (
    DOMAIN_ROOTS,
    FAULTS,
    FULL_NEEDS_DENY,
    NO_DENY,
    NOT_RUN,
    OWNERS,
    SELECTABLE,
    STANDARDS_URL,
    USAGE,
    Changed,
    Check,
    Homes,
    Ran,
    RanWith,
    Tools,
    check_environment,
    checks,
    configurations,
    domain_files,
    failed,
    full,
    full_extra,
    holds_every,
    in_order,
    includes_another,
    is_cargo_configuration,
    key_tools,
    key_tree,
    missing_replay,
    named_domains,
    no_standards,
    not_proved,
    pass_key,
    passed_jobs,
    plain_jobs,
    prereview_check,
    proof_line,
    proof_name,
    proved_lines,
    ran_with_digest,
    report,
    results,
    reused,
    standards_rev,
    started_jobs,
    stopped,
    unresolved,
    untracked_state,
)
from sm_tools.lane.shell.changes import changed_files, changed_since
from sm_tools.lane.shell.scratch import scratch
from sm_tools.shell.process import git

STOPPING = (signal.SIGHUP, signal.SIGINT, signal.SIGTERM)
UNPROVED_WITHOUT_DATA = FrozenList(("replay", "faults"))
ARGUMENTS = FrozenList(((), ("--full",)))
PIDFILE = "gate.pid"
WITNESS = Path("collab/witness.toml")


def out(*arguments: str) -> str:
    return git(*arguments).stdout.strip()


def changed_domains(base: str) -> FrozenList[str]:
    committed = out(
        "diff",
        "--name-only",
        "--no-renames",
        f"{base}...HEAD",
        "--",
        *DOMAIN_ROOTS,
    ).splitlines()
    status = git(
        "status",
        "--porcelain",
        "--no-renames",
        "--untracked-files=all",
        "--",
        *DOMAIN_ROOTS,
    ).stdout
    paths = (*committed, *(line[3:] for line in status.splitlines()))
    return FrozenList(
        name
        for name in named_domains(paths)
        if all(Path(path).is_file() for path in domain_files(name))
    )


def homes() -> Homes:
    home = Path(os.environ.get("HOME", "/"))
    return Homes(
        home=home,
        cargo=Path(os.environ.get("CARGO_HOME") or home / ".cargo"),
        xdg=Path(os.environ.get("XDG_CONFIG_HOME") or home / ".config"),
        temp=scratch(),
    )


def any_include(configs: Sequence[Path]) -> bool:
    for config in configs:
        if is_cargo_configuration(config) and config.is_file():
            try:
                text = config.read_text(errors="replace")
            except OSError:
                return True
            if includes_another(text):
                return True
    return False


def digest(path: Path) -> str:
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError as error:
        return str(error)


def rustc_version(rust: Path) -> str:
    try:
        rustc = subprocess.run(
            (str(rust / "rustc"), "--version"),
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError as error:
        return str(error)
    return rustc.stdout + rustc.stderr


def ran_with(rust: Path, deny: Path | None, configs: Sequence[Path]) -> str:
    return ran_with_digest(
        RanWith(
            rustc=rustc_version(rust),
            deny=f"cargo-deny {deny} {digest(deny)}" if deny else None,
            python=sys.executable,
            version=sys.version,
            environment=FrozenOrderedDict(os.environ),
            configurations=FrozenList(
                f"{config} {digest(config)}"
                for config in configs
                if config.is_file() or config.is_symlink()
            ),
        )
    )


def unrecorded(top: Path, configs: Sequence[Path]) -> bool:
    others = git(
        "-C", str(top), "ls-files", "-o", "--exclude-per-directory=.gitignore"
    ).stdout
    return untracked_state(
        out("status", "--porcelain", "--untracked-files=all"),
        out("ls-files", "-v"),
        others,
    ) or any_include(configs)


def key_of(base: str, rust: Path, deny: Path | None) -> str | None:
    top = Path(out("rev-parse", "--show-toplevel"))
    configs = FrozenList(Path(path) for path in configurations(top, homes()))
    if unrecorded(top, configs):
        return None
    left = git("merge-base", base, "HEAD")
    if left.returncode != 0:
        return None
    return pass_key(
        out("rev-parse", "HEAD^{tree}"),
        out("rev-parse", left.stdout.strip() + "^{tree}"),
        ran_with(rust, deny, configs),
    )


class StoppedError(Exception):
    pass


def stop(number: int, _frame: object) -> NoReturn:
    for each in STOPPING:
        _ = signal.signal(each, signal.SIG_IGN)
    for child in children():
        with contextlib.suppress(ProcessLookupError):
            os.killpg(child, signal.SIGTERM)
    raise StoppedError(signal.Signals(number).name)


def children() -> FrozenList[int]:
    found: list[int] = []
    for task in Path(f"/proc/{os.getpid()}/task").iterdir():
        with contextlib.suppress(OSError):
            found.extend(
                int(pid) for pid in (task / "children").read_text().split()
            )
    return FrozenList(found)


def ended(status: int) -> str:
    if status < 0:
        return f"killed by {signal.Signals(-status).name}"
    return f"exit {status}"


def run_check(check: Check) -> Ran:
    environment = check_environment(check, os.environ)
    log: list[str] = []
    began = time.monotonic()
    for command in check.commands:
        try:
            done = subprocess.run(
                command,
                env=environment,
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                errors="replace",
                check=False,
                process_group=0,
            )
        except OSError as error:
            return Ran(
                check,
                NOT_RUN,
                "not run",
                FrozenList((*log, str(error))),
                elapsed(began),
            )
        log.extend(done.stdout.splitlines())
        if done.returncode != 0:
            return Ran(
                check,
                done.returncode,
                ended(done.returncode),
                FrozenList(log),
                elapsed(began),
            )
    return Ran(check, 0, ended(0), FrozenList(log), elapsed(began))


def elapsed(began: float) -> int:
    return round(time.monotonic() - began)


def waited(futures: Sequence[Future[Ran]]) -> str:
    try:
        _ = wait(futures)
    except StoppedError as stopping:
        return str(stopping)
    return ""


def branch() -> str:
    return out("branch", "--show-current")


def stamp() -> str:
    return f"{out('rev-parse', '--short', 'HEAD')} {branch()}"


def changed(base: str) -> Changed:
    group = groups(changed_files(base))
    return Changed(
        rust=group["rust"],
        python=group["python"],
        faults=changed_since(base, FAULTS),
        selectable=changed_since(base, SELECTABLE),
        owners=changed_since(base, OWNERS),
        domains=changed_domains(base),
        rom=group["rom"],
        vectors=group["adjusted"],
        engine=group["engine"],
    )


def toolchain() -> tuple[Path, Path | None]:
    cargo = shutil.which("cargo")
    rust = Path(
        os.environ.get("SM_RUST_BIN") or (Path(cargo).parent if cargo else ".")
    )
    home = Path(
        os.environ.get("CARGO_HOME")
        or Path(os.environ.get("HOME", "/")) / ".cargo"
    )
    deny = shutil.which("cargo-deny") or str(home / "bin/cargo-deny")
    return rust, Path(deny) if os.access(deny, os.X_OK) else None


def fetch(rev: str, place: Path) -> None:
    place.parent.mkdir(parents=True, exist_ok=True)
    building = Path(tempfile.mkdtemp(prefix=f"{rev}.", dir=place.parent))
    for arguments in (
        ("init", "-q"),
        ("fetch", "-q", "--depth", "1", STANDARDS_URL, rev),
        ("checkout", "-q", "FETCH_HEAD"),
    ):
        if git(*arguments, cwd=building).returncode != 0:
            shutil.rmtree(building)
            return
    try:
        _ = building.rename(place)
    except OSError:
        shutil.rmtree(building)


def standards(top: Path) -> Path | None:
    if chosen := os.environ.get("STANDARDS"):
        place = Path(chosen)
        rev = None
    else:
        rev = standards_rev((top / "tools/pyproject.toml").read_text())
        place = scratch() / "sm-standards" / str(rev)
        if rev and not (place / "python/check.sh").is_file():
            fetch(rev, place)
    if (place / "python/check.sh").is_file():
        return place
    print(no_standards(rev, place))
    return None


def passes() -> Path:
    return Path(
        os.environ.get("SM_GATE_PASSED") or scratch() / "sm-gate-passed"
    )


def recorded_proof(key: str) -> Proof | None:
    path = passes() / proof_name(key)
    try:
        return from_toml(path.read_text(encoding="utf-8"))
    except OSError, ProofError:
        return None


def reused_line(key: str, wanted: Sequence[str]) -> str | None:
    proof = recorded_proof(key)
    if proof is None or not holds_every(tuple(proof.jobs), wanted):
        return None
    return "\n".join((
        reused(f"{proof.commit[:9]} {proof.recorded}"),
        proof_line(passes() / proof_name(key)),
    ))


def reuse(
    key: str | None, prereview: Ran, *, deny: bool, wanted: Sequence[str]
) -> int | None:
    line = (
        reused_line(key, wanted)
        if key and os.environ.get("SM_GATE_FRESH") != "1"
        else None
    )
    if line is None:
        return None
    if prereview.status != 0:
        print("\n".join((*report(prereview), f"GATE FAILED {branch()}")))
        return 1
    print(line)
    if not deny:
        print(NO_DENY)
    print(f"GATE OK {stamp()}")
    return 0


def now() -> str:
    return dt.datetime.now(dt.UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def recordable(key: str | None) -> bool:
    return bool(
        key
        and not out("status", "--porcelain", "--untracked-files=all")
        and out("rev-parse", "HEAD^{tree}") == key_tree(key)
    )


def record_proof(
    key: str | None, base: str, ran: Sequence[Ran], started: Sequence[str]
) -> Path | None:
    if not key or not recordable(key):
        return None
    left = out("merge-base", base, "HEAD")
    proof = Proof(
        commit=out("rev-parse", "HEAD"),
        tree=key_tree(key),
        base=left,
        base_tree=out("rev-parse", f"{left}^{{tree}}"),
        tools=key_tools(key),
        recorded=now(),
        jobs=passed_jobs(ran, started),
    )
    passed = passes()
    passed.mkdir(parents=True, exist_ok=True)
    path = passed / proof_name(key)
    _ = path.write_text(to_toml(proof), encoding="utf-8")
    return path


def gate(base: str, *, full_proof: bool = False) -> int:
    pidfile = Path(
        out("rev-parse", "--path-format=absolute", "--git-path", PIDFILE)
    )
    with pidfile.open("a+", encoding="utf-8") as held:
        try:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            _ = held.seek(0)
            print(
                f"GATE REFUSED: gate {held.read().strip()} runs in this worktree"
            )
            print(f"GATE FAILED {branch()}")
            return 1
        _ = held.truncate(0)
        _ = held.write(f"{os.getpid()}\n")
        held.flush()
        handlers = FrozenList(
            (number, signal.signal(number, stop)) for number in STOPPING
        )
        try:
            return checked(base, full_proof=full_proof)
        except StoppedError as stopping:
            print(stopped(str(stopping)))
            print(f"GATE FAILED {branch()}")
            return 1
        finally:
            for number, handler in handlers:
                _ = signal.signal(number, handler)
            _ = held.truncate(0)


def witness(top: Path) -> None:
    path = scratch() / WITNESS
    if path.is_file():
        read: dict[str, str] = tomllib.loads(path.read_text("utf-8"))
        for name, value in read.items():
            _ = os.environ.setdefault(name, str((top / value).resolve()))


def replay_missing() -> str | None:
    present = FrozenList(
        value for value in os.environ.values() if value and Path(value).exists()
    )
    if missing := missing_replay(os.environ, present):
        return missing
    return current(Path(os.environ["SM_CACHE"]).parent)


def run_all(planned: Sequence[Check]) -> tuple[FrozenList[Ran], str]:
    heavy = FrozenList(check for check in planned if check.heavy)
    light = FrozenList(check for check in planned if not check.heavy)
    limit = max(1, int(os.environ.get("SM_GATE_HEAVY") or "2"))
    futures: list[Future[Ran]] = []
    with (
        ThreadPoolExecutor(max_workers=max(1, len(light))) as pool,
        ThreadPoolExecutor(max_workers=limit) as builds,
    ):
        try:
            futures.extend(pool.submit(run_check, check) for check in light)
            futures.extend(builds.submit(run_check, check) for check in heavy)
        except StoppedError as stopping:
            _ = waited(futures)
            return FrozenList(future.result() for future in futures), str(
                stopping
            )
        stopping = waited(futures)
    return FrozenList(future.result() for future in futures), stopping


@dataclass(frozen=True, slots=True)
class Plan:
    base: str
    key: str | None
    found: Changed
    missing: str | None
    started: FrozenList[str]
    full_proof: bool
    deny: bool


def plan_of(
    base: str, key: str | None, *, full_proof: bool, deny: bool
) -> Plan:
    found = changed(base)
    missing = replay_missing() if full_proof and found.rom else None
    return Plan(
        base=base,
        key=key,
        found=found,
        missing=missing,
        started=FrozenList(
            job
            for job in started_jobs(found)
            if not (missing and job in UNPROVED_WITHOUT_DATA)
        ),
        full_proof=full_proof,
        deny=deny,
    )


def planned_checks(
    plan: Plan, rust: Path, deny: Path | None
) -> FrozenList[Check] | None:
    top = Path(out("rev-parse", "--show-toplevel"))
    standard = standards(top) if plan.found.python else None
    if plan.found.python and standard is None:
        return None
    tools = Tools(
        rust, deny, sys.executable, f"{rust}:{os.environ.get('PATH', '')}", top
    )
    planned = checks(tools, plan.found, plan.base, standard)
    if not plan.full_proof:
        return planned
    receipts = Path(tempfile.mkdtemp(prefix="gate-receipts.", dir=scratch()))
    fulls = full(tools, plan.found, receipts, replay=plan.missing is None)
    return FrozenList((*full_extra(planned, fulls), *fulls))


def finish(plan: Plan, ran: Sequence[Ran], stopping: str) -> int:
    lines = results(ran, plan.found, plan.base, deny=plan.deny)
    if lines:
        print("\n".join(lines))
    if plan.missing:
        print(not_proved(plan.missing))
    if stopping:
        print(stopped(stopping))
    if failed(ran) or stopping:
        print(f"GATE FAILED {branch()}")
        return 1
    if plan.full_proof:
        print("\n".join(proved_lines(passed_jobs(ran, plan.started))))
    path = record_proof(plan.key, plan.base, ran, plan.started)
    if path:
        print(proof_line(path))
    print(f"GATE OK {stamp()}")
    return 0


def checked(base: str, *, full_proof: bool = False) -> int:
    rust, deny = toolchain()
    if full_proof and deny is None:
        print("\n".join((FULL_NEEDS_DENY, f"GATE FAILED {branch()}")))
        return 1
    prereview = run_check(prereview_check(base, sys.executable))
    key = key_of(base, rust, deny)
    plan = plan_of(base, key, full_proof=full_proof, deny=deny is not None)
    reused_status = reuse(
        key,
        prereview,
        deny=plan.deny,
        wanted=plan.started if full_proof else plain_jobs(plan.started),
    )
    if reused_status is not None:
        return reused_status
    planned = planned_checks(plan, rust, deny)
    if planned is None:
        print(f"GATE FAILED {branch()}")
        return 1
    finished, stopping = run_all(planned)
    return finish(plan, in_order(finished, prereview), stopping)


def run(arguments: Sequence[str]) -> int:
    if tuple(arguments) not in ARGUMENTS:
        print(USAGE, file=sys.stderr)
        return 2
    base = os.environ.get("SM_GATE_BASE") or "origin/main"
    if git("rev-parse", "--verify", "-q", f"{base}^{{commit}}").returncode != 0:
        print(unresolved(base))
        return 2
    if arguments:
        witness(Path(out("rev-parse", "--show-toplevel")))
    return gate(base, full_proof=bool(arguments))


def main() -> int:
    return run(sys.argv[1:])
