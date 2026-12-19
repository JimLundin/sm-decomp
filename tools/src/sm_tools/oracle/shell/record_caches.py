import os
import sys
from concurrent.futures import ThreadPoolExecutor
from ctypes import CDLL, c_char_p, c_int, c_uint, get_errno
from fcntl import LOCK_EX, LOCK_NB, flock
from functools import partial
from os import devnull, fsencode, strerror
from pathlib import Path
from shlex import split
from shutil import which
from subprocess import PIPE, STDOUT, run
from time import monotonic
from typing import Final, final
lazy from typing import TextIO

from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Err, catching
lazy from std.collections import ReadableMapping, ReadableSequence

from sm_tools.oracle.core.record_caches import (
    BUNDLE_PARTS,
    JOBS_ARGUMENT,
    JOBS_REFUSAL,
    POSITIVE,
    ROW,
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
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.io import perform_io, temporary_directory
from sm_tools.shell.process import streamed

RENAME_EXCHANGE: Final = 2
AT_FDCWD: Final = -100
AMBIENT: Final = os.environ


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
        watches: ReadableSequence[str],
        log: Path | None = None,
    ) -> str | None:
        command = cache_check_command(
            self.checker,
            recording=self.recording(),
            cache=str(cache),
            row=row,
            watches=watches,
        )
        with (
            perform_io(log.open, "a", encoding="utf-8")
            if log
            else perform_io(Path(devnull).open, "w", encoding="utf-8")
        ) as errors:
            done = perform_io(
                run,
                command,
                stdout=PIPE,
                stderr=errors,
                text=True,
                check=False,
                env=self.environment,
            )
        return done.stdout.strip() if done.returncode == 0 else None


def exchange(source: Path, *, target: Path) -> None:
    rename = CDLL(None, use_errno=True).renameat2
    if rename(
        c_int(AT_FDCWD),
        c_char_p(fsencode(source)),
        c_int(AT_FDCWD),
        c_char_p(fsencode(target)),
        c_uint(RENAME_EXCHANGE),
    ):
        error = get_errno()
        raise OSError(error, strerror(error), str(target))


def publish(source: Path, *, target: Path) -> None:
    if perform_io(target.exists) or perform_io(target.is_symlink):
        perform_io(exchange, source, target=target)
    else:
        _ = perform_io(source.rename, target)


def said(text: str) -> None:
    _ = sys.stdout.write(f"{text}\n")
    _ = sys.stdout.flush()


def record_row(row: str, *, batch: Batch) -> bool:
    if ROW.fullmatch(row):
        return record_valid(batch, row=row)
    _ = sys.stderr.write(f"{invalid_row(row)}\n")
    _ = sys.stderr.flush()
    return False


def wait_for_row(lock: TextIO, *, row: str) -> None:
    said(waits(row))
    flock(lock, LOCK_EX)


@catching(BlockingIOError)
def try_lock_row(lock: TextIO) -> None:
    flock(lock, LOCK_EX | LOCK_NB)


def lock_row(lock: TextIO, *, row: str) -> None:
    if isinstance(try_lock_row(lock), Err):
        wait_for_row(lock, row=row)


def record_valid(batch: Batch, *, row: str) -> bool:
    with (batch.cache / ".locks" / row).open("a", encoding="utf-8") as lock:
        lock_row(lock, row=row)
        return record_locked(batch, row=row)


def record_locked(batch: Batch, *, row: str) -> bool:
    if (batch.bundle / "pads" / f"{row}.pads").is_file():
        return record_padded(batch, row=row)
    said(no_pads(row))
    return False


def held_frames(batch: Batch, *, row: str, requested: str) -> str | None:
    if not (batch.cache / row / "lean.txt").is_file():
        return None
    return batch.cache_check(batch.cache, row=row, watches=(requested,))


def carried_watches(batch: Batch, *, row: str, requested: str) -> str:
    if not (batch.cache / row / "lean.txt").is_file():
        return requested
    combined = batch.cache_check(
        batch.cache, row=row, watches=("--carry-watches", requested)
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
    started = monotonic()
    with temporary_directory(prefix=".record.", parent=batch.cache) as stage:
        staged = stage / "cache"
        command = corpus_command(
            batch.oracle,
            recording=batch.recording(),
            cache=str(staged),
            row=row,
            watches=requested,
        )
        with perform_io(log.open, "w", encoding="utf-8") as output:
            status = perform_io(
                run,
                command,
                stdout=output,
                stderr=STDOUT,
                check=False,
                env=batch.environment,
            ).returncode
            if status != 0:
                _ = output.write(oracle_exit(status))
        seconds = round(monotonic() - started)
        frames = (
            batch.cache_check(staged, row=row, watches=(requested,), log=log)
            if status == 0
            else None
        )
        published = frames is not None
        if published:
            publish(staged / row, target=target)
            said(recorded(row, frames=frames, seconds=seconds))
    if not published:
        said(failed(row, seconds=seconds, log=str(log)))
    return published


def cache_reader(environment: ReadableMapping[str, str]) -> FrozenList[str]:
    artifacts = Path(environment.get("CARGO_TARGET_DIR") or ROOT / "target")
    if checker := environment.get("SM_TOOLS"):
        return FrozenList((checker, "cache-check"))
    _ = streamed(
        *build_command(str(ROOT / "Cargo.toml"), artifacts=str(artifacts)),
        check=True,
        env=environment,
    )
    return FrozenList((str(artifacts / "verify/cache-check"),))


def missing_input(bundle: Path, *, rom: Path) -> str | None:
    for part in BUNDLE_PARTS:
        if not (bundle / part).is_dir():
            return missing_bundle_part(str(bundle / part))
    return None if perform_io(rom.is_file) else missing_rom(str(rom))


def reader_refusal(
    checker: ReadableSequence[str],
    *,
    lock: Path,
    environment: ReadableMapping[str, str],
) -> str | None:
    executable, *_ = checker
    if not which(executable, path=environment.get("PATH")):
        return reader_unavailable(executable)
    listed = perform_io(
        run,
        lock_rows_command(checker, lock=str(lock)),
        stdout=PIPE,
        text=True,
        check=False,
        env=FrozenOrderedDict(environment.items()),
    )
    if not lists_lock_rows(listed.returncode, output=listed.stdout):
        return no_lock_rows(executable)
    return None


def record_rows(
    arguments: ReadableSequence[str],
    *,
    rows: ReadableSequence[str],
    environment: ReadableMapping[str, str],
) -> int:
    bundle, rom, cache = (Path(argument) for argument in arguments[1:4])
    lock = Path(
        environment.get("SM_LOCK") or ROOT / "scenarios/locks/lsnes.toml"
    )
    checker = cache_reader(environment)
    if refusal := reader_refusal(checker, lock=lock, environment=environment):
        _ = sys.stderr.write(f"{refusal}\n")
        return 2
    oracle = FrozenList(
        split(environment.get("ORACLE") or str(ROOT / "target/verify/oracle"))
    )
    work = Batch(
        bundle=bundle,
        rom=rom,
        cache=cache,
        lock=lock,
        oracle=oracle,
        checker=checker,
        environment=FrozenOrderedDict(environment.items()),
    )
    with ThreadPoolExecutor(max_workers=int(jobs_of(arguments))) as workers:
        done = FrozenList(workers.map(partial(record_row, batch=work), rows))
    return 0 if all(done) else 1


def batch(
    arguments: ReadableSequence[str],
    *,
    stdin: TextIO,
    environment: ReadableMapping[str, str],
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
        else perform_io(Path(rows_file).read_text, encoding="utf-8")
    )
    rows = rows_of(source)
    if not rows:
        return 0
    return record_rows(arguments, rows=rows, environment=environment)
