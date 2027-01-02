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
from typing import Final, Protocol, final
from zipfile import ZipFile
lazy from collections.abc import Callable, Iterator

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.consumers import grouped
from std.record import record, stateful
from std.result import Err, Ok, catching, raised
lazy from std.collections import OrderedMapping, OrderedSequence, OrderedSet

from sm_tools.core.ci.replay_data import CIPHER
from sm_tools.core.oracle.raw_record import Streams, full_refusal
from sm_tools.core.oracle.relock import (
    ALL_PHASES,
    BUNDLE,
    MOVIES,
    USAGE,
    Captured,
    Cut,
    Derivation,
    IndexedSeed,
    Member,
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
from sm_tools.shell.application import repository_data
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    is_file,
    matching_files,
    read_bytes,
    temporary_directory,
    text_output,
)
from sm_tools.shell.application.process import foreground, output, streamed
from sm_tools.shell.application.repository_data import MovieSeeds
from sm_tools.shell.application.timing import timer
from sm_tools.shell.interfaces.ci.replay_data import (
    cipher_env,
    normalized,
    sha256,
)

LOCK: Final = ROOT / "scenarios/locks/lsnes.toml"
MOVIE_TABLES: Final = ROOT / "movies"
TABLE_PREFIX: Final = "room-seeds-"
INITIAL_MOVIE_MEMBERS: Final = (
    "authors",
    "branchname.0",
    "controlsversion",
    "coreversion",
    "gametype",
    "projectid",
    "rom.hint",
    "rom.sha256",
    "starttime.second",
    "starttime.subsecond",
    "subtitles",
    "systemid",
)

type Tables = FrozenOrderedDict[str, FrozenOrderedDict[int, TableSeed]]


def seed_path(directory: Path, *, capture: str, index: int) -> Path:
    return directory / capture / seed_name(index)


def is_seed_state(state: Path) -> bool:
    return (
        state.stem.isdecimal()
        and state.stem == seed_name(int(state.stem))
        and is_file(state)
    )


def held_seeds(directory: Path) -> OrderedSet[Seed]:
    return FrozenOrderedSet.of(
        (state.parent.name, int(state.stem))
        for state in sorted(matching_files(directory, "*/*.lss"))
        if is_seed_state(state)
    )


def table_seeds(
    path: Path,
) -> OrderedMapping[str, FrozenOrderedDict[int, TableSeed]]:
    rows = repository_data.read(path, schema=MovieSeeds).get("seed")
    entries = FrozenList.of(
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
    return raised(indexed_seeds(entries))


def room_table_entries() -> Iterator[
    tuple[str, FrozenOrderedDict[int, TableSeed]]
]:
    return (
        (capture, seeds)
        for path in sorted(MOVIE_TABLES.glob(f"{TABLE_PREFIX}*.toml"))
        for capture, seeds in table_seeds(path).items()
    )


def ladder_texts(ladders: Path) -> OrderedMapping[str, str]:
    return FrozenOrderedDict.of_pairs(
        (movie, file_task((ladders / movie / "ladder.txt").read_text))
        for movie in MOVIES.values()
        if is_file(ladders / movie / "ladder.txt")
    )


def plan_seeds(native: Path, *, ladders: Path) -> FrozenList[str]:
    seeds: OrderedMapping[str, OrderedMapping[int, TableSeed]] = (
        FrozenOrderedDict(source=room_table_entries())
    )
    result = plan(
        repository_data.seed_starts(ROOT / LOCK),
        held=file_task(held_seeds, native),
        seeds=seeds,
        ladders=ladder_texts(ladders),
    )
    return raised(result)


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
    running = FrozenList.of(job for job in schedule.started if not job.done())
    if len(running) >= jobs:
        _ = wait(running, return_when=FIRST_COMPLETED)
    if schedule.last is not None:
        sleep(max(0.0, schedule.last + stagger - monotonic()))
    begun = monotonic()
    return Staggered(
        started=FrozenList(*schedule.started, pool.submit(task)), last=begun
    )


def run_staggered(
    jobs: int,
    *,
    stagger: float,
    tasks: OrderedSequence[Callable[[], None]],
) -> None:
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        initial = Staggered(started=FrozenList(), last=None)
        schedule = reduce(
            partial(submitted, pool=pool, jobs=jobs, stagger=stagger),
            tasks,
            initial,
        )
    for job in schedule.started:
        job.result()


class Execute(Protocol):
    def __call__(
        self,
        command: OrderedSequence[str],
        *,
        log: Path,
        check: bool = False,
    ) -> int: ...


def logged(
    command: OrderedSequence[str],
    *,
    log: Path,
    check: bool = False,
) -> int:
    with text_output(log) as output:
        return foreground(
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
@stateful
class Relock:
    plan: Path
    out: Path
    logs: Path
    windows: FrozenOrderedSet[str]
    environment: FrozenOrderedDict[str, str]
    tables: Tables
    locked: Path | None = None
    execute: Execute = logged

    def setting(self, name: str) -> str:
        value = self.environment.get(name)
        if not value:
            message = f"set {name}"
            raise ValueError(message)
        return value

    def _staggered(self, tasks: OrderedSequence[Callable[[], None]]) -> None:
        run_staggered(
            int(self.environment.get("JOBS") or 8),
            stagger=float(self.environment.get("STAGGER") or 4),
            tasks=tasks,
        )

    def _player(self, movie: str) -> Player:
        oracle, rom = self.setting("ORACLE"), self.setting("ROM")
        inputs = Path(self.setting("INPUTS")) / f"{movie}.inputs"
        return Player(oracle=oracle, rom=rom, inputs=str(inputs))

    def _native_table(
        self,
        label: str,
        *,
        capture: str,
        seeds: str,
    ) -> FrozenList[str]:
        table = self.logs / "tables" / f"{label}-{capture}.toml"
        _ = file_task(table.write_text, seeds)
        ensure_directory(self.out / capture)
        return FrozenList(
            "--native-seeds",
            str(table),
            str(self.out / capture),
        )

    def _window_start(
        self,
        window: Window,
        *,
        initial_movie: Path | None,
    ) -> FrozenList[str]:
        if initial_movie is not None:
            return FrozenList("--initial-movie", str(initial_movie))
        if window.rung <= 0:
            return FrozenList()
        ladders = Path(self.setting("LADDERS"))
        state = ladders / window.movie / f"{window.rung:06d}.lss"
        return FrozenList("--from", str(state), str(window.rung))

    def _window(
        self,
        window: Window,
        *,
        initial_movie: Path | None = None,
    ) -> None:
        label = (
            initial_movie.stem
            if initial_movie
            else f"{window.movie}-{window.rung}"
        )
        tables = FrozenList.of(
            self._native_table(label, capture=capture, seeds=seeds)
            for capture, seeds in window_tables(window).items()
        )
        arguments = FrozenList(
            *(argument for table in tables for argument in table),
            *self._window_start(window, initial_movie=initial_movie),
        )
        command = movie_command(
            self._player(window.movie),
            frames=window_frames(window),
            arguments=arguments,
        )
        log = self.logs / f"{label}.log"
        duration = timer()
        status = self.execute(command, log=log)
        seconds = round(duration())
        with log.open("a", encoding="utf-8") as output:
            _ = output.write(window_log(window, status=status, seconds=seconds))
        said(window_done(window, status=status, seconds=seconds))
        if status != 0:
            message = f"window {label} failed, see {log}"
            raise ValueError(message)
        for cut in window.cuts:
            stem = seed_path(self.out, capture=cut.capture, index=cut.index)
            if refusal := full_refusal(
                recorded_bytes(stem, log=log), streams=Streams.PPU
            ):
                message = f"{stem}: {refusal}"
                raise ValueError(message)

    def cut_phase(self) -> None:
        order = window_order(planned_cuts(self.plan, self.windows))
        _ = (self.logs / "windows.txt").write_text(window_listing(order))
        self._staggered(
            FrozenList.of(
                partial(self._window, window, initial_movie=initial_movie)
                for group in order
                for window, initial_movie in project_windows(
                    group, locked=self.locked, logs=self.logs
                )
            )
        )

    def _derive(self, derivation: Derivation) -> None:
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
        status = self.execute(command, log=log)
        with log.open("a", encoding="utf-8") as output:
            _ = output.write(derived(derivation, status=status) + "\n")
        said(derive_done(derivation, status=status))

    def derive_phase(self) -> None:
        self._staggered(
            FrozenList.of(
                partial(self._derive, derivation)
                for derivation in planned_derivations(
                    self.plan, self.windows, out=self.out
                )
            )
        )

    def realign_phase(self) -> None:
        for cut in planned_cuts(self.plan, self.windows):
            stem = seed_path(self.out, capture=cut.capture, index=cut.index)
            record = stem.with_suffix(".record")
            if not is_file(record):
                continue
            captured = captured_wram(
                self.environment, capture=cut.capture, index=cut.index
            )
            expected = expected_at(self.tables, cut, captured=captured)
            match realign_counter(read_bytes(record), expected=expected):
                case Ok(int() as counter) if expected is not None:
                    self._realign(
                        cut, stem=stem, counter=counter, expected=expected
                    )
                case Err(error):
                    message = f"{cut.capture}:{cut.index}: {error}"
                    raise ValueError(message)
                case _:
                    pass

    def _realign(
        self,
        cut: Cut,
        *,
        stem: Path,
        counter: int,
        expected: int,
    ) -> None:
        table = self.logs / "tables" / f"realign-{cut.capture}-{cut.index}.toml"
        _ = file_task(
            table.write_text,
            seed_toml(
                cut.capture, index=cut.index, room=cut.room, frame=cut.frame + 1
            ),
        )
        with temporary_directory(
            prefix="realign-", parent=stem.parent
        ) as stage:
            command = realign_command(
                self._player(cut.movie),
                state=f"{stem}.lss",
                cut=cut,
                table_name=str(table),
                realigned=str(stage),
            )
            log = self.logs / f"realign-{cut.capture}-{cut.index}.log"
            _ = self.execute(command, log=log, check=True)
            output = stage / seed_name(cut.index)
            verdict = check_cut(
                cut,
                record=recorded_bytes(output, log=log),
                expected=expected,
                streams=Streams.PPU,
                captured=captured_wram(
                    self.environment, capture=cut.capture, index=cut.index
                ),
            )
            if not verdict.passed:
                raise ValueError(verdict.line)
            for suffix in (".lss", ".record"):
                _ = file_task(
                    output.with_suffix(suffix).replace, stem.with_suffix(suffix)
                )
        said(realign_done(cut, counter=counter, expected=expected))

    def check_cut(self, cut: Cut) -> Verdict:
        stem = seed_path(self.out, capture=cut.capture, index=cut.index)
        state, record = stem.with_suffix(".lss"), stem.with_suffix(".record")
        if not is_file(state) or not is_file(record):
            return check_cut(cut, record=None, expected=None, captured=None)
        captured = captured_wram(
            self.environment, capture=cut.capture, index=cut.index
        )
        expected = expected_at(self.tables, cut, captured=captured)
        return check_cut(
            cut,
            record=read_bytes(record),
            expected=expected,
            captured=captured,
        )

    def _check_derivation(self, derivation: Derivation) -> Verdict:
        stem = seed_path(
            self.out, capture=derivation.capture, index=derivation.index
        )
        log = self.logs / f"derive-{derivation.capture}.log"
        seeded = is_file(stem.with_suffix(".lss")) and is_file(
            stem.with_suffix(".words")
        )
        return check_derivation(
            derivation,
            seeded=seeded,
            log=file_task(log.read_text, encoding="utf-8")
            if is_file(log)
            else None,
        )

    def check_phase(self) -> bool:
        found, made = (
            planned_cuts(self.plan, self.windows),
            planned_derivations(self.plan, self.windows, out=self.out),
        )
        verdicts = FrozenList(
            *(self.check_cut(cut) for cut in found),
            *(self._check_derivation(derivation) for derivation in made),
        )
        failures = sum(not verdict.passed for verdict in verdicts)
        compared = sum(verdict.compared for verdict in verdicts)
        summary = check_summary(
            len(found) + len(made), compared=compared, failures=failures
        )
        lines = (*(verdict.line for verdict in verdicts), summary)
        _ = file_task(
            (self.logs / "check.txt").write_text,
            "".join(f"{line}\n" for line in lines),
        )
        _ = sys.stdout.write(f"{summary}\n")
        return failures == 0

    def run(self, phase: str) -> bool:
        ensure_directory(self.logs / "tables")
        ensure_directory(self.out)
        steps = raised(phase_steps(phase))
        if "cut" in steps:
            self.cut_phase()
        if "realign" in steps:
            self.realign_phase()
        if "derive" in steps:
            self.derive_phase()
        return "check" not in steps or self.check_phase()


def initial_movie_members(cut: Cut, *, locked: Path) -> FrozenList[Member]:
    state = seed_path(locked / "seeds", capture=cut.capture, index=cut.index)
    with ZipFile(state.with_suffix(".lss")) as archive:
        names = FrozenOrderedSet.of(archive.namelist())
        if len(archive.infolist()) != len(names):
            message = f"{state}: duplicate saved state member"
            raise ValueError(message)
        if missing := FrozenOrderedSet.of(INITIAL_MOVIE_MEMBERS) - names:
            message = (
                f"{state}: missing initial movie members {', '.join(missing)}"
            )
            raise ValueError(message)
        return FrozenList.of(
            (name, archive.read(name)) for name in INITIAL_MOVIE_MEMBERS
        )


def planned_cuts(plan: Path, windows: OrderedSet[str]) -> OrderedSequence[Cut]:
    text = file_task(plan.read_text, encoding="utf-8")
    return FrozenList.of(
        cuts(
            text,
            windows=windows,
        )
    )


def planned_derivations(
    plan: Path,
    windows: OrderedSet[str],
    *,
    out: Path,
) -> OrderedSequence[Derivation]:
    planned = derivations(
        file_task(plan.read_text, encoding="utf-8"),
        windows=windows,
        out_held=file_task(held_seeds, out),
    )
    return FrozenList.of(planned)


def expected_at(
    tables: Tables,
    cut: Cut,
    *,
    captured: Captured | None,
) -> int | None:
    seeds = tables.get(cut.capture, FrozenOrderedDict[int, TableSeed]())
    wram = captured.wram if captured else None
    return expected_counter(seeds.get(cut.index), captured=wram)


def project_windows(
    window: Window,
    *,
    locked: Path | None,
    logs: Path,
) -> Iterator[tuple[Window, Path | None]]:
    if locked is None or window.rung > 0:
        yield window, None
        return
    by_project = grouped(
        by=partial(initial_movie_members, locked=locked)
    ).reduced(window.cuts)
    for index, (metadata, project_cuts) in enumerate(by_project.items(), 1):
        path = logs / f"{window.movie}-{window.rung}-{index}.lsmv"
        with ZipFile(path, "w") as movie:
            for name, content in metadata:
                movie.writestr(name, content)
            movie.writestr("input", b"")
            movie.writestr("rerecords", b"0\n")
            movie.writestr("rrdata", b"")
        yield (
            Window(movie=window.movie, rung=window.rung, cuts=project_cuts),
            path,
        )


def recorded_bytes(stem: Path, *, log: Path) -> bytes:
    state, record = stem.with_suffix(".lss"), stem.with_suffix(".record")
    if not is_file(state) or not is_file(record):
        message = f"{stem.name}: missing saved state or record, see {log}"
        raise ValueError(message)
    return read_bytes(record)


def captured_wram(
    environment: OrderedMapping[str, str],
    *,
    capture: str,
    index: int,
) -> Captured | None:
    found = next(
        (
            file
            for directory in environment.get("CAPTURES", "").split()
            for file in sorted(
                matching_files(
                    Path(directory) / "target/seeds" / capture,
                    f"{seed_name(index)}-*-wram.bin",
                )
            )
        ),
        None,
    )
    return Captured(path=found, wram=read_bytes(found)) if found else None


def members(path: Path) -> FrozenList[tuple[str, bytes]]:
    with ZipFile(path) as archive:
        return FrozenList.of(
            (info.filename, archive.read(info)) for info in archive.infolist()
        )


def same_native_state(old: Path, *, new: Path) -> bool:
    return same_state(members(old), new=members(new))


def pack(tree: Path, *, rom: Path) -> None:
    env = cipher_env(rom)
    plain = tree.with_name(f"{BUNDLE}.tar.gz")
    with (
        file_task(plain.open, "wb") as raw,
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
    if decrypted.stdout != read_bytes(plain):
        raise ValueError(not_decrypted(name))
    _ = sys.stdout.write(
        f"{pinned(name, digest=sha256(encrypted), path_text=str(encrypted))}\n"
    )


def compared(old: Path, *, work: Path, capture: str, index: str) -> str:
    was = old / "seeds" / capture / index
    new = work / "seeds" / capture / index
    name = f"{capture}:{index}"
    if not is_file(new.with_suffix(".record")) or not is_file(
        new.with_suffix(".lss")
    ):
        return f"FAIL {name} not cut"
    before = read_bytes(was.with_suffix(".record"))
    after = read_bytes(new.with_suffix(".record"))
    if refusal := record_refusal(name, before=before, after=after):
        return refusal
    same = same_native_state(
        was.with_suffix(".lss"), new=new.with_suffix(".lss")
    )
    return state_verdict(name, same=same)


def recut_targets_of(
    records: OrderedSequence[Path],
    *,
    rows: OrderedSequence[str],
    lock_path: Path,
) -> OrderedSequence[tuple[str, str]]:
    names = FrozenList.of((path.parent.name, path.stem) for path in records)
    lock = repository_data.seed_starts(lock_path)
    lock_name = str(lock_path)
    wanted = FrozenOrderedSet.of(
        raised(lock_start(lock, row=row, lock_name=lock_name)) for row in rows
    )
    return recut_targets(names, wanted=wanted)


def recut_seeds(
    old: Path,
    plan_path: Path,
    *,
    work: Path,
    targets: OrderedSequence[tuple[str, str]],
    environment: OrderedMapping[str, str],
) -> Relock:
    logs = work / "logs"
    lines = recut_lines(file_task(plan_path.read_text, encoding="utf-8"))
    recut = logs / "plan.txt"
    updated = recut_plan(targets, lines=lines, plan_name=str(plan_path))
    _ = file_task(
        recut.write_text,
        raised(updated),
    )
    duration = timer()
    relock = Relock(
        plan=recut,
        out=work / "seeds",
        logs=logs,
        windows=FrozenOrderedSet[str](),
        environment=FrozenOrderedDict(source=environment.items()),
        tables=FrozenOrderedDict(source=room_table_entries()),
        locked=old,
    )
    _ = relock.run("cut")
    _ = relock.run("realign")
    _ = sys.stdout.write(f"cut in {round(duration())}s\n")
    return relock


def recut_failures(
    old: Path,
    *,
    work: Path,
    targets: OrderedSequence[tuple[str, str]],
) -> FrozenList[str]:
    report = FrozenList.of(
        compared(old, work=work, capture=capture, index=index)
        for capture, index in targets
    )
    failures = FrozenList.of(line for line in report if line.startswith("FAIL"))
    summary = recut_summary(len(targets), failures=len(failures))
    _ = file_task(
        (work / "logs" / "compare.txt").write_text,
        "".join(f"{line}\n" for line in (*report, summary)),
    )
    _ = sys.stdout.write(f"{summary}\n")
    return failures


def repacked(
    old: Path,
    *,
    work: Path,
    targets: OrderedSequence[tuple[str, str]],
    relock: Relock,
) -> None:
    tree = file_task(replace_records, old, work=work, targets=targets)
    rom = Path(relock.setting("ROM"))
    pack(tree, rom=rom)


def replace_records(
    old: Path,
    *,
    work: Path,
    targets: OrderedSequence[tuple[str, str]],
) -> Path:
    tree = work / BUNDLE
    seeds = work / "seeds"
    file_task(rmtree, tree, ignore_errors=True)
    _ = file_task(copytree, old, tree)
    for capture, index in targets:
        _ = file_task(
            copyfile,
            seeds / capture / f"{index}.record",
            tree / "seeds" / capture / f"{index}.record",
        )
    return tree


def check_old_states(old: Path, *, lock_path: Path) -> None:
    lock = repository_data.read(lock_path, schema=repository_data.ReplayLock)
    for row in lock.get("row", FrozenList()):
        start = row.get("start")
        match row.get("seed_record"):
            case str(pin) if start != "power-on":
                pass
            case _:
                continue
        capture, index = repository_data.seed_start(
            lock_path, identity=row.get("id"), start=start
        )
        check_seed_state(
            seed_path(old / "seeds", capture=capture, index=index), pin=pin
        )


def check_seed_state(stem: Path, *, pin: str) -> None:
    state = stem.with_suffix(".lss")
    if not is_file(state) and not is_file(stem.with_suffix(".record")):
        return
    if not is_file(state) or sha256(state) != pin:
        message = f"{state}: saved state differs from the lock"
        raise ValueError(message)


@final
@record
class Recut:
    old: Path
    plan: Path
    work: Path
    lock: Path = LOCK


def ppu_recut(
    source: Recut,
    *,
    rows: OrderedSequence[str],
    environment: OrderedMapping[str, str],
) -> bool:
    old, work = source.old, source.work
    records = file_task(sorted, file_task((old / "seeds").rglob, "*.record"))
    targets = recut_targets_of(
        FrozenList.of(records), rows=rows, lock_path=source.lock
    )
    if not targets:
        message = "no seed records to re-cut"
        raise ValueError(message)
    for path in records:
        selected = (path.parent.name, path.stem) in targets
        expected = Streams.NONE if selected else None
        if refusal := full_refusal(read_bytes(path), streams=expected):
            message = f"{path}: {refusal}"
            raise ValueError(message)
    check_old_states(old, lock_path=source.lock)
    ensure_directory(work / "logs")
    _ = sys.stdout.write(f"{recut_count(targets)}\n")
    relock = recut_seeds(
        old, source.plan, work=work, targets=targets, environment=environment
    )
    if failures := recut_failures(old, work=work, targets=targets):
        _ = sys.stderr.write("\n".join(failures) + "\n")
        return False
    repacked(old, work=work, targets=targets, relock=relock)
    return True


@catching(ValueError)
def dispatch(
    arguments: OrderedSequence[str],
    *,
    environment: OrderedMapping[str, str],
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
                windows=FrozenOrderedSet.of(windows),
                environment=FrozenOrderedDict(source=environment.items()),
                tables=FrozenOrderedDict(source=room_table_entries()),
            )
            return 0 if relock.run(phase) else 1
        case ["ppu-recut", old, plan_path, work, *rows]:
            recut = ppu_recut(
                Recut(old=Path(old), plan=Path(plan_path), work=Path(work)),
                rows=FrozenList.of(rows),
                environment=environment,
            )
            return 0 if recut else 1
        case _:
            _ = sys.stderr.write(f"{USAGE}\n")
            return 2


def run(
    arguments: OrderedSequence[str],
    *,
    environment: OrderedMapping[str, str],
) -> int:
    match result := dispatch(arguments, environment=environment):
        case Ok(status):
            return status
        case _:
            _ = sys.stderr.write(f"relock: {result.error}\n")
            return 2
