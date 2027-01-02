import os
import sys
from concurrent.futures import ThreadPoolExecutor
from ctypes import CDLL, c_char_p, c_int, c_uint, get_errno
from functools import partial
from os import devnull, fsencode, strerror
from pathlib import Path
from shlex import split
from subprocess import PIPE, STDOUT
from typing import Final, final
lazy from typing import TextIO

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import ROW
from sm_tools.core.oracle.record_caches import (
    BUNDLE_PARTS,
    JOBS_ARGUMENT,
    JOBS_REFUSAL,
    POSITIVE,
    STANDARD_INPUT,
    USAGE,
    Recording,
    build_command,
    cache_check_command,
    cached,
    corpus_command,
    failed,
    invalid_row,
    jobs_of,
    lists_lock_rows,
    lock_rows_command,
    missing_bundle_part,
    missing_rom,
    no_lock_rows,
    no_pads,
    oracle_exit,
    reader_unavailable,
    recorded,
    rows_of,
    usable_arguments,
    waits,
)
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.io import (
    file_task,
    is_directory,
    is_file,
    locked_file,
    temporary_directory,
    text_output,
)
from sm_tools.shell.application.process import (
    foreground,
    installed_program,
    streamed,
)
from sm_tools.shell.application.timing import timer

RENAME_EXCHANGE: Final = 2
AT_FDCWD: Final = -100
AMBIENT: Final = FrozenOrderedDict.of(os.environ)


@final
@record
class Batch:
    bundle: Path
    rom: Path
    cache: Path
    lock: Path
    oracle: FrozenList[str]
    checker: FrozenList[str]
    environment: FrozenOrderedDict[str, str]

    def recording(self) -> Recording:
        return Recording(
            lock=str(self.lock), bundle=str(self.bundle), rom=str(self.rom)
        )

    def cache_check(
        self,
        cache: Path,
        *,
        row: str,
        watches: OrderedSequence[str],
        log: Path | None = None,
    ) -> str | None:
        command = cache_check_command(
            self.checker,
            recording=self.recording(),
            cache=str(cache),
            row=row,
            watches=watches,
        )
        with text_output(log or Path(devnull), append=True) as errors:
            done = foreground(
                command,
                stdout=PIPE,
                stderr=errors,
                check=False,
                env=self.environment,
            )
        return done.stdout.strip() if done.returncode == 0 else None


def exchange(source: Path, *, target: Path) -> None:
    rename = CDLL(None, use_errno=True).renameat2
    source_bytes = fsencode(source)
    target_bytes = fsencode(target)
    if rename(
        c_int(AT_FDCWD),
        c_char_p(source_bytes),
        c_int(AT_FDCWD),
        c_char_p(target_bytes),
        c_uint(RENAME_EXCHANGE),
    ):
        error = get_errno()
        raise OSError(error, strerror(error), str(target))


def publish(source: Path, *, target: Path) -> None:
    if file_task(target.exists) or file_task(target.is_symlink):
        exchange(source, target=target)
    else:
        _ = file_task(source.rename, target)


def said(text: str) -> None:
    _ = sys.stdout.write(f"{text}\n")
    _ = sys.stdout.flush()


def record_row(row: str, *, batch: Batch) -> bool:
    if ROW.fullmatch(row):
        return record_valid(batch, row=row)
    _ = sys.stderr.write(f"{invalid_row(row)}\n")
    _ = sys.stderr.flush()
    return False


def record_valid(batch: Batch, *, row: str) -> bool:
    waiting = partial(said, waits(row))
    with (
        text_output(batch.cache / ".locks" / row, append=True) as lock,
        locked_file(lock, waiting=waiting),
    ):
        return record_locked(batch, row=row)


def record_locked(batch: Batch, *, row: str) -> bool:
    if is_file(batch.bundle / "pads" / f"{row}.pads"):
        return record_padded(batch, row=row)
    said(no_pads(row))
    return False


def held_frames(batch: Batch, *, row: str, requested: str) -> str | None:
    if not is_file(batch.cache / row / "lean.txt"):
        return None
    return batch.cache_check(
        batch.cache,
        row=row,
        watches=FrozenList(requested),
    )


def carried_watches(batch: Batch, *, row: str, requested: str) -> str:
    if not is_file(batch.cache / row / "lean.txt"):
        return requested
    combined = batch.cache_check(
        batch.cache, row=row, watches=FrozenList("--carry-watches", requested)
    )
    return combined if combined is not None else requested


def record_padded(batch: Batch, *, row: str) -> bool:
    requested = batch.environment.get("WATCH_PCS", "")
    match held_frames(batch, row=row, requested=requested):
        case None:
            return record_fresh(
                batch,
                row=row,
                requested=carried_watches(batch, row=row, requested=requested),
            )
        case frames:
            said(cached(row, frames=frames))
            return True


def record_fresh(batch: Batch, *, row: str, requested: str) -> bool:
    target = batch.cache / row
    log = batch.cache / ".logs" / f"{row}.log"
    duration = timer()
    with temporary_directory(prefix=".record.", parent=batch.cache) as stage:
        staged = stage / "cache"
        command = corpus_command(
            batch.oracle,
            recording=batch.recording(),
            cache=str(staged),
            row=row,
            watches=requested,
        )
        with text_output(log) as output:
            status = foreground(
                command,
                stdout=output,
                stderr=STDOUT,
                check=False,
                env=batch.environment,
            ).returncode
            if status != 0:
                _ = output.write(oracle_exit(status))
        seconds = round(duration())
        frames = (
            batch.cache_check(
                staged,
                row=row,
                watches=FrozenList(requested),
                log=log,
            )
            if status == 0
            else None
        )
        published = frames is not None
        if published:
            file_task(publish, staged / row, target=target)
            said(recorded(row, frames=frames, seconds=seconds))
    if not published:
        message = failed(row, seconds=seconds, log=str(log))
        said(message)
    return published


def cache_reader(environment: OrderedMapping[str, str]) -> FrozenList[str]:
    artifacts = Path(environment.get("CARGO_TARGET_DIR") or ROOT / "target")
    if checker := environment.get("SM_TOOLS"):
        return FrozenList(checker, "cache-check")
    command = build_command(str(ROOT / "Cargo.toml"), artifacts=str(artifacts))
    _ = streamed(
        *command,
        check=True,
        env=environment,
    )
    return FrozenList(str(artifacts / "verify/cache-check"))


def missing_input(bundle: Path, *, rom: Path) -> str | None:
    for part in BUNDLE_PARTS:
        if not is_directory(bundle / part):
            return missing_bundle_part(str(bundle / part))
    return None if is_file(rom) else missing_rom(str(rom))


def reader_refusal(
    checker: OrderedSequence[str],
    *,
    lock: Path,
    environment: OrderedMapping[str, str],
) -> str | None:
    executable, *_ = checker
    if not installed_program(executable, search_path=environment.get("PATH")):
        return reader_unavailable(executable)
    command = lock_rows_command(checker, lock=str(lock))
    listed = foreground(
        command,
        stdout=PIPE,
        check=False,
        env=environment,
    )
    if not lists_lock_rows(listed.returncode, output=listed.stdout):
        return no_lock_rows(executable)
    return None


def record_rows(
    arguments: OrderedSequence[str],
    *,
    rows: OrderedSequence[str],
    environment: OrderedMapping[str, str],
) -> int:
    bundle, rom, cache = (Path(argument) for argument in arguments[1:4])
    lock = Path(
        environment.get("SM_LOCK") or ROOT / "scenarios/locks/lsnes.toml"
    )
    checker = cache_reader(environment)
    if refusal := reader_refusal(checker, lock=lock, environment=environment):
        _ = sys.stderr.write(f"{refusal}\n")
        return 2
    oracle = FrozenList.of(
        split(environment.get("ORACLE") or str(ROOT / "target/verify/oracle"))
    )
    work = Batch(
        bundle=bundle,
        rom=rom,
        cache=cache,
        lock=lock,
        oracle=oracle,
        checker=checker,
        environment=FrozenOrderedDict(source=environment.items()),
    )
    jobs = int(jobs_of(arguments))
    with ThreadPoolExecutor(max_workers=jobs) as workers:
        worker = partial(record_row, batch=work)
        done = FrozenList.of(workers.map(worker, rows))
    return 0 if all(done) else 1


def batch(
    arguments: OrderedSequence[str],
    *,
    stdin: TextIO,
    environment: OrderedMapping[str, str],
) -> int:
    if not usable_arguments(arguments):
        _ = sys.stderr.write(f"{USAGE}\n")
        return 2
    jobs = jobs_of(arguments)
    if not POSITIVE.fullmatch(jobs):
        _ = sys.stderr.write(f"{JOBS_REFUSAL}\n")
        return 2
    rows_file, *paths = arguments[:JOBS_ARGUMENT]
    bundle, rom, cache = (Path(path) for path in paths)
    if missing := missing_input(bundle, rom=rom):
        _ = sys.stderr.write(f"{missing}\n")
        return 1
    (cache / ".logs").mkdir(parents=True, exist_ok=True)
    (cache / ".locks").mkdir(exist_ok=True)
    source = (
        stdin.read()
        if rows_file == STANDARD_INPUT
        else file_task(Path(rows_file).read_text, encoding="utf-8")
    )
    rows = rows_of(source)
    if not rows:
        return 0
    return record_rows(arguments, rows=rows, environment=environment)
