import subprocess
import sys
import tarfile
from concurrent.futures import FIRST_COMPLETED, Future, ThreadPoolExecutor, wait
from functools import partial, reduce
from gzip import GzipFile
from pathlib import Path
from shutil import copyfile, copytree, rmtree
from subprocess import DEVNULL, STDOUT
from tarfile import GNU_FORMAT
from time import monotonic, sleep
from typing import Final, final
from zipfile import ZipFile
lazy from collections.abc import Callable, Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
from std.result import Ok, catching, raised
lazy from std.collections import (
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.ci.core.replay_data import CIPHER
from sm_tools.ci.shell.replay_data import cipher_env, normalized, sha256
from sm_tools.oracle.core.relock import (
    ALL_PHASES,
    BUNDLE,
    MOVIES,
    USAGE,
    Captured,
    Cut,
    Derivation,
    IndexedSeed,
    Player,
    Seed,
    TableSeed,
    Verdict,
    Window,
    bundle_name,
    check_cut,
    check_derivation,
    check_summary,
    cuts,
    derivations,
    derive_command,
    derive_done,
    derived,
    expected_counter,
    indexed_seeds,
    lock_start,
    movie_command,
    not_decrypted,
    phase_steps,
    pinned,
    plan,
    realign_command,
    realign_counter,
    realign_done,
    record_refusal,
    recut_count,
    recut_lines,
    recut_plan,
    recut_summary,
    recut_targets,
    same_state,
    seed_name,
    seed_toml,
    state_verdict,
    window_done,
    window_frames,
    window_listing,
    window_log,
    window_order,
    window_tables,
)
from sm_tools.shell import repository_data
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.io import collect_io, perform_io
from sm_tools.shell.process import output, streamed
from sm_tools.shell.repository_data import MovieSeeds

LOCK: Final = ROOT / "scenarios/locks/lsnes.toml"
MOVIE_TABLES: Final = ROOT / "movies"
TABLE_PREFIX: Final = "room-seeds-"

type Tables = FrozenOrderedDict[str, FrozenOrderedDict[int, TableSeed]]


def seed_path(directory: Path, *, capture: str, index: int) -> Path:
    return directory / capture / seed_name(index)


def is_seed_state(state: Path) -> bool:
    return (
        state.stem.isdecimal()
        and state.stem == seed_name(int(state.stem))
        and perform_io(state.is_file)
    )


def held_seeds(directory: Path) -> OrderedSet[Seed]:
    return perform_io(scan_seeds, directory)


def scan_seeds(directory: Path) -> OrderedSet[Seed]:
    return FrozenOrderedSet(
        (state.parent.name, int(state.stem))
        for state in sorted(collect_io(directory.glob, "*/*.lss"))
        if is_seed_state(state)
    )


def table_seeds(
    path: Path,
) -> OrderedMapping[str, FrozenOrderedDict[int, TableSeed]]:
    rows = repository_data.read(path, schema=MovieSeeds).get("seed")
    return raised(
        indexed_seeds(
            FrozenList(
                IndexedSeed(
                    capture=capture,
                    index=entry.get("room_index"),
                    seed=TableSeed(
                        room=row.get("room"),
                        movie_frame=row.get("movie_frame"),
                        nmi=entry.get("nmi"),
                    ),
                )
                for row in rows
                for capture, entry in row.get("capture").items()
            )
        )
    )


def room_table_entries() -> Iterator[
    tuple[str, FrozenOrderedDict[int, TableSeed]]
]:
    return (
        (capture, seeds)
        for path in sorted(MOVIE_TABLES.glob(f"{TABLE_PREFIX}*.toml"))
        for capture, seeds in table_seeds(path).items()
    )


def ladder_texts(ladders: Path) -> OrderedMapping[str, str]:
    return FrozenOrderedDict(
        (movie, (ladders / movie / "ladder.txt").read_text())
        for movie in MOVIES.values()
        if (ladders / movie / "ladder.txt").is_file()
    )


def plan_seeds(native: Path, *, ladders: Path) -> FrozenList[str]:
    return raised(
        plan(
            repository_data.seed_starts(ROOT / LOCK),
            held=held_seeds(native),
            seeds=FrozenOrderedDict(room_table_entries()),
            ladders=ladder_texts(ladders),
        )
    )


@final
class Staggered:
    def __init__(
        self,
        *,
        started: OrderedSequence[Future[None]],
        last: float | None,
    ) -> None:
        self.started: Final = started
        self.last: Final = last


def submitted(
    schedule: Staggered,
    task: Callable[[], None],
    *,
    pool: ThreadPoolExecutor,
    jobs: int,
    stagger: float,
) -> Staggered:
    running = FrozenList(job for job in schedule.started if not job.done())
    if len(running) >= jobs:
        _ = wait(running, return_when=FIRST_COMPLETED)
    if schedule.last is not None:
        sleep(max(0.0, schedule.last + stagger - monotonic()))
    begun = monotonic()
    return Staggered(
        started=FrozenList((*schedule.started, pool.submit(task))), last=begun
    )


def run_staggered(
    jobs: int, *, stagger: float, tasks: ReadableSequence[Callable[[], None]]
) -> None:
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        schedule = reduce(
            partial(submitted, pool=pool, jobs=jobs, stagger=stagger),
            tasks,
            Staggered(started=FrozenList(), last=None),
        )
    for job in schedule.started:
        job.result()


def logged(
    command: OrderedSequence[str], *, log: Path, check: bool = False
) -> int:
    with perform_io(log.open, "w", encoding="utf-8") as output:
        return perform_io(
            subprocess.run,
            command,
            stdin=DEVNULL,
            stdout=output,
            stderr=STDOUT,
            check=check,
        ).returncode


def said(text: str) -> None:
    _ = sys.stdout.write(f"{text}\n")
    _ = sys.stdout.flush()


@final
@record
class Relock:
    plan: Path
    out: Path
    logs: Path
    windows: FrozenOrderedSet[str]
    environment: FrozenOrderedDict[str, str]
    tables: Tables

    def setting(self, name: str) -> str:
        value = self.environment.get(name)
        if not value:
            message = f"set {name}"
            raise ValueError(message)
        return value

    def staggered(self, tasks: ReadableSequence[Callable[[], None]]) -> None:
        run_staggered(
            int(self.environment.get("JOBS") or 8),
            stagger=float(self.environment.get("STAGGER") or 4),
            tasks=tasks,
        )

    def cuts(self) -> OrderedSequence[Cut]:
        return FrozenList(
            cuts(self.plan.read_text(encoding="utf-8"), windows=self.windows)
        )

    def derivations(self) -> OrderedSequence[Derivation]:
        return FrozenList(
            derivations(
                self.plan.read_text(encoding="utf-8"),
                windows=self.windows,
                out_held=held_seeds(self.out),
            )
        )

    def player(self, movie: str) -> Player:
        oracle, rom = self.setting("ORACLE"), self.setting("ROM")
        inputs = Path(self.setting("INPUTS")) / f"{movie}.inputs"
        return Player(oracle=oracle, rom=rom, inputs=str(inputs))

    def native_table(
        self, window: Window, *, capture: str, seeds: str
    ) -> FrozenList[str]:
        table = (
            self.logs
            / "tables"
            / f"{window.movie}-{window.rung}-{capture}.toml"
        )
        _ = table.write_text(seeds)
        (self.out / capture).mkdir(parents=True, exist_ok=True)
        return FrozenList((
            "--native-seeds",
            str(table),
            str(self.out / capture),
        ))

    def window_start(self, window: Window) -> FrozenList[str]:
        if window.rung <= 0:
            return FrozenList()
        ladders = Path(self.setting("LADDERS"))
        state = ladders / window.movie / f"{window.rung:06d}.lss"
        return FrozenList(("--from", str(state), str(window.rung)))

    def window(self, window: Window) -> None:
        tables = FrozenList(
            self.native_table(window, capture=capture, seeds=seeds)
            for capture, seeds in window_tables(window).items()
        )
        arguments = FrozenList((
            *(argument for table in tables for argument in table),
            *self.window_start(window),
        ))
        command = movie_command(
            self.player(window.movie),
            frames=window_frames(window),
            arguments=arguments,
        )
        log = self.logs / f"{window.movie}-{window.rung}.log"
        begun = monotonic()
        status = logged(command, log=log)
        seconds = round(monotonic() - begun)
        with log.open("a", encoding="utf-8") as output:
            _ = output.write(window_log(window, status=status, seconds=seconds))
        said(window_done(window, status=status, seconds=seconds))

    def cut_phase(self) -> None:
        order = window_order(self.cuts())
        _ = (self.logs / "windows.txt").write_text(window_listing(order))
        self.staggered(
            FrozenList(partial(self.window, window) for window in order)
        )

    def derive(self, derivation: Derivation) -> None:
        log = self.logs / f"derive-{derivation.capture}.log"
        base = seed_path(
            self.out, capture=derivation.base, index=derivation.base_index
        )
        seed = seed_path(
            self.out, capture=derivation.capture, index=derivation.index
        )
        command = derive_command(
            self.setting("ORACLE"),
            rom=self.setting("ROM"),
            base=f"{base}.lss",
            seed=f"{seed}.lss",
            words=derivation.words,
        )
        status = logged(command, log=log)
        with log.open("a", encoding="utf-8") as output:
            _ = output.write(derived(derivation, status=status) + "\n")
        said(derive_done(derivation, status=status))

    def derive_phase(self) -> None:
        self.staggered(
            FrozenList(
                partial(self.derive, derivation)
                for derivation in self.derivations()
            )
        )

    def expected(self, cut: Cut, *, captured: Captured | None) -> int | None:
        seeds = self.tables.get(
            cut.capture, FrozenOrderedDict[int, TableSeed]()
        )
        wram = captured.wram if captured else None
        return expected_counter(seeds.get(cut.index), captured=wram)

    def realign_phase(self) -> None:
        for cut in self.cuts():
            stem = seed_path(self.out, capture=cut.capture, index=cut.index)
            record = stem.with_suffix(".record")
            if not record.is_file():
                continue
            data = record.read_bytes()
            captured = captured_wram(
                self.environment, capture=cut.capture, index=cut.index
            )
            expected = self.expected(cut, captured=captured)
            match realign_counter(data, expected=expected), expected:
                case int() as counter, int() as wanted:
                    self.realign(
                        cut, stem=stem, counter=counter, expected=wanted
                    )
                case _:
                    pass

    def realign(
        self, cut: Cut, *, stem: Path, counter: int, expected: int
    ) -> None:
        table = self.logs / "tables" / f"realign-{cut.capture}-{cut.index}.toml"
        _ = table.write_text(
            seed_toml(
                cut.capture, index=cut.index, room=cut.room, frame=cut.frame + 1
            )
        )
        realigned = self.logs / "realign"
        realigned.mkdir(exist_ok=True)
        command = realign_command(
            self.player(cut.movie),
            state=f"{stem}.lss",
            cut=cut,
            table_path=str(table),
            realigned=str(realigned),
        )
        log = self.logs / f"realign-{cut.capture}-{cut.index}.log"
        _ = logged(command, log=log, check=True)
        for suffix in (".lss", ".record"):
            _ = (realigned / f"{seed_name(cut.index)}{suffix}").replace(
                stem.with_suffix(suffix)
            )
        said(realign_done(cut, counter=counter, expected=expected))

    def check_cut(self, cut: Cut) -> Verdict:
        stem = seed_path(self.out, capture=cut.capture, index=cut.index)
        state, record = stem.with_suffix(".lss"), stem.with_suffix(".record")
        if not state.is_file() or not record.is_file():
            return check_cut(cut, record=None, expected=None, captured=None)
        captured = captured_wram(
            self.environment, capture=cut.capture, index=cut.index
        )
        expected = self.expected(cut, captured=captured)
        return check_cut(
            cut,
            record=record.read_bytes(),
            expected=expected,
            captured=captured,
        )

    def check_derivation(self, derivation: Derivation) -> Verdict:
        stem = seed_path(
            self.out, capture=derivation.capture, index=derivation.index
        )
        log = self.logs / f"derive-{derivation.capture}.log"
        seeded = (
            stem.with_suffix(".lss").is_file()
            and stem.with_suffix(".words").is_file()
        )
        return check_derivation(
            derivation,
            seeded=seeded,
            log=log.read_text(encoding="utf-8") if log.is_file() else None,
        )

    def check_phase(self) -> bool:
        found, made = self.cuts(), self.derivations()
        verdicts = FrozenList((
            *(self.check_cut(cut) for cut in found),
            *(self.check_derivation(derivation) for derivation in made),
        ))
        failures = sum(not verdict.passed for verdict in verdicts)
        compared = sum(verdict.compared for verdict in verdicts)
        summary = check_summary(
            len(found) + len(made), compared=compared, failures=failures
        )
        lines = (*(verdict.line for verdict in verdicts), summary)
        _ = (self.logs / "check.txt").write_text(
            "".join(f"{line}\n" for line in lines)
        )
        _ = sys.stdout.write(f"{summary}\n")
        return failures == 0

    def run(self, phase: str) -> bool:
        (self.logs / "tables").mkdir(parents=True, exist_ok=True)
        self.out.mkdir(parents=True, exist_ok=True)
        steps = raised(phase_steps(phase))
        if "cut" in steps:
            self.cut_phase()
        if "realign" in steps:
            self.realign_phase()
        if "derive" in steps:
            self.derive_phase()
        return "check" not in steps or self.check_phase()


def captured_wram(
    environment: ReadableMapping[str, str], *, capture: str, index: int
) -> Captured | None:
    found = next(
        (
            file
            for directory in environment.get("CAPTURES", "").split()
            for file in sorted(
                (Path(directory) / "target/seeds" / capture).glob(
                    f"{seed_name(index)}-*-wram.bin"
                )
            )
        ),
        None,
    )
    return Captured(path=found, wram=found.read_bytes()) if found else None


def members(path: Path) -> FrozenList[tuple[str, bytes]]:
    with ZipFile(path) as archive:
        return FrozenList(
            (info.filename, archive.read(info)) for info in archive.infolist()
        )


def same_native_state(old: Path, *, new: Path) -> bool:
    return same_state(members(old), new=members(new))


def pack(tree: Path, *, rom: Path) -> None:
    env = cipher_env(rom)
    plain = tree.with_name(f"{BUNDLE}.tar.gz")
    with (
        plain.open("wb") as raw,
        GzipFile("", "wb", 9, raw, mtime=0) as compressed,
        tarfile.open(
            fileobj=compressed, mode="w", format=GNU_FORMAT
        ) as archive,
    ):
        archive.add(tree, BUNDLE, filter=normalized)
    name = bundle_name(sha256(plain))
    encrypted = tree.with_name(name)
    _ = streamed(
        *CIPHER,
        "-salt",
        "-in",
        str(plain),
        "-out",
        str(encrypted),
        env=env,
        check=True,
    )
    decrypted = output(
        *CIPHER, "-d", "-in", str(encrypted), env=env, check=True
    )
    if decrypted.stdout != plain.read_bytes():
        raise ValueError(not_decrypted(name))
    _ = sys.stdout.write(
        f"{pinned(name, digest=sha256(encrypted), path=str(encrypted))}\n"
    )


def compared(old: Path, *, work: Path, capture: str, index: str) -> str:
    was = old / "seeds" / capture / index
    new = work / "seeds" / capture / index
    name = f"{capture}:{index}"
    if (
        not new.with_suffix(".record").is_file()
        or not new.with_suffix(".lss").is_file()
    ):
        return f"FAIL {name} not cut"
    before = was.with_suffix(".record").read_bytes()
    after = new.with_suffix(".record").read_bytes()
    if refusal := record_refusal(name, before=before, after=after):
        return refusal
    same = same_native_state(
        was.with_suffix(".lss"), new=new.with_suffix(".lss")
    )
    return state_verdict(name, same=same)


def recut_targets_of(
    old: Path, *, rows: ReadableSequence[str]
) -> OrderedSequence[tuple[str, str]]:
    records = FrozenList(
        (path.parent.name, path.stem)
        for path in (old / "seeds").rglob("*.record")
    )
    lock = repository_data.seed_starts(ROOT / LOCK)
    wanted = FrozenOrderedSet(
        raised(lock_start(lock, row=row, lock_path=str(LOCK))) for row in rows
    )
    return recut_targets(records, wanted=wanted)


def recut_seeds(
    plan_path: Path,
    *,
    work: Path,
    targets: ReadableSequence[tuple[str, str]],
    environment: ReadableMapping[str, str],
) -> Relock:
    logs = work / "logs"
    lines = recut_lines(perform_io(plan_path.read_text, encoding="utf-8"))
    recut = logs / "plan.txt"
    _ = recut.write_text(
        raised(recut_plan(targets, lines=lines, plan_path=str(plan_path)))
    )
    begun = monotonic()
    relock = Relock(
        plan=recut,
        out=work / "seeds",
        logs=logs,
        windows=FrozenOrderedSet[str](),
        environment=FrozenOrderedDict(environment.items()),
        tables=FrozenOrderedDict(room_table_entries()),
    )
    _ = relock.run("cut")
    _ = relock.run("realign")
    _ = sys.stdout.write(f"cut in {round(monotonic() - begun)}s\n")
    return relock


def recut_failures(
    old: Path, *, work: Path, targets: ReadableSequence[tuple[str, str]]
) -> FrozenList[str]:
    report = FrozenList(
        compared(old, work=work, capture=capture, index=index)
        for capture, index in targets
    )
    failures = FrozenList(line for line in report if line.startswith("FAIL"))
    summary = recut_summary(len(targets), failures=len(failures))
    _ = (work / "logs" / "compare.txt").write_text(
        "".join(f"{line}\n" for line in (*report, summary))
    )
    _ = sys.stdout.write(f"{summary}\n")
    return failures


def repacked(
    old: Path,
    *,
    work: Path,
    targets: ReadableSequence[tuple[str, str]],
    relock: Relock,
) -> None:
    tree = work / BUNDLE
    perform_io(
        copy_recut_seeds, old, tree=tree, seeds=work / "seeds", targets=targets
    )
    pack(tree, rom=Path(relock.setting("ROM")))


def copy_recut_seeds(
    old: Path,
    *,
    tree: Path,
    seeds: Path,
    targets: ReadableSequence[tuple[str, str]],
) -> None:
    perform_io(rmtree, tree, ignore_errors=True)
    _ = perform_io(copytree, old, tree)
    for capture, index in targets:
        _ = perform_io(
            copyfile,
            seeds / capture / f"{index}.record",
            tree / "seeds" / capture / f"{index}.record",
        )


def ppu_recut(
    old: Path,
    *,
    plan_path: Path,
    work: Path,
    rows: ReadableSequence[str],
    environment: ReadableMapping[str, str],
) -> bool:
    (work / "logs").mkdir(parents=True, exist_ok=True)
    targets = recut_targets_of(old, rows=rows)
    _ = sys.stdout.write(f"{recut_count(targets)}\n")
    relock = recut_seeds(
        plan_path, work=work, targets=targets, environment=environment
    )
    if failures := recut_failures(old, work=work, targets=targets):
        _ = sys.stderr.write("\n".join(failures) + "\n")
        return False
    repacked(old, work=work, targets=targets, relock=relock)
    return True


@catching(ValueError)
def dispatch(
    arguments: ReadableSequence[str], *, environment: ReadableMapping[str, str]
) -> int:
    match arguments:
        case ["plan", native, ladders]:
            planned = plan_seeds(Path(native), ladders=Path(ladders))
            _ = sys.stdout.write("\n".join(planned) + "\n")
            return 0
        case ["cut", plan_path, out, logs, *rest]:
            phase, *windows = rest or (ALL_PHASES,)
            relock = Relock(
                plan=Path(plan_path),
                out=Path(out),
                logs=Path(logs),
                windows=FrozenOrderedSet(windows),
                environment=FrozenOrderedDict(environment.items()),
                tables=FrozenOrderedDict(room_table_entries()),
            )
            return 0 if relock.run(phase) else 1
        case ["ppu-recut", old, plan_path, work, *rows]:
            recut = ppu_recut(
                Path(old),
                plan_path=Path(plan_path),
                work=Path(work),
                rows=rows,
                environment=environment,
            )
            return 0 if recut else 1
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2


def run(
    arguments: ReadableSequence[str], *, environment: ReadableMapping[str, str]
) -> int:
    match result := dispatch(arguments, environment=environment):
        case Ok(status):
            return status
        case _:
            _ = sys.stderr.write(f"relock: {result.error}\n")
            return 2
