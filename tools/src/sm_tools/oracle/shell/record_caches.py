import ctypes
import fcntl
import functools
import os
import shlex
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from io import BytesIO, TextIOWrapper
from pathlib import Path
from shutil import which
from subprocess import STDOUT
lazy from collections.abc import Mapping, Sequence
lazy from typing import TextIO

from std.collections import FrozenList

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
from sm_tools.shell.process import output, streamed

RENAME_EXCHANGE = 2
AT_FDCWD = -100
AMBIENT = os.environ


@dataclass(frozen=True, slots=True)
class Batch:
    bundle: Path
    rom: Path
    cache: Path
    lock: Path
    oracle: FrozenList[str]
    checker: FrozenList[str]
    environment: Mapping[str, str]

    def recording(self) -> Recording:
        return Recording(str(self.lock), str(self.bundle), str(self.rom))

    def cache_check(
        self, cache: Path, row: str, *watches: str, log: Path | None = None
    ) -> str | None:
        command = cache_check_command(
            self.checker, self.recording(), str(cache), row, watches
        )
        with (
            log.open("a", encoding="utf-8")
            if log
            else Path(os.devnull).open("w", encoding="utf-8")
        ) as errors:
            done = output(*command, stderr=errors, env=self.environment)
        encoding = "utf-8" if sys.flags.utf8_mode else "locale"
        with TextIOWrapper(BytesIO(done.stdout), encoding=encoding) as stdout:
            frames = stdout.read().strip()
        return frames if done.returncode == 0 else None


def exchange(source: Path, target: Path) -> None:
    rename = ctypes.CDLL(None, use_errno=True).renameat2
    rename.argtypes = (
        ctypes.c_int,
        ctypes.c_char_p,
        ctypes.c_int,
        ctypes.c_char_p,
        ctypes.c_uint,
    )
    if rename(
        AT_FDCWD,
        os.fsencode(source),
        AT_FDCWD,
        os.fsencode(target),
        RENAME_EXCHANGE,
    ):
        error = ctypes.get_errno()
        raise OSError(error, os.strerror(error), str(target))


def publish(source: Path, target: Path) -> None:
    if target.exists() or target.is_symlink():
        exchange(source, target)
    else:
        _ = source.rename(target)


def record(batch: Batch, row: str) -> bool:
    if ROW.fullmatch(row):
        return record_valid(batch, row)
    print(invalid_row(row), file=sys.stderr, flush=True)
    return False


def record_valid(batch: Batch, row: str) -> bool:
    with (batch.cache / ".locks" / row).open("a", encoding="utf-8") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print(waits(row), flush=True)
            fcntl.flock(lock, fcntl.LOCK_EX)
        return record_locked(batch, row)


def record_locked(batch: Batch, row: str) -> bool:
    if (batch.bundle / "pads" / f"{row}.pads").is_file():
        return record_padded(batch, row)
    print(no_pads(row), flush=True)
    return False


def held_frames(batch: Batch, row: str, requested: str) -> str | None:
    if not (batch.cache / row / "lean.txt").is_file():
        return None
    return batch.cache_check(batch.cache, row, requested)


def carried_watches(batch: Batch, row: str, requested: str) -> str:
    if not (batch.cache / row / "lean.txt").is_file():
        return requested
    combined = batch.cache_check(batch.cache, row, "--carry-watches", requested)
    return combined if combined is not None else requested


def record_padded(batch: Batch, row: str) -> bool:
    requested = batch.environment.get("WATCH_PCS", "")
    match held_frames(batch, row, requested):
        case None:
            return record_fresh(
                batch, row, carried_watches(batch, row, requested)
            )
        case frames:
            print(cached(row, frames), flush=True)
            return True


def record_fresh(batch: Batch, row: str, requested: str) -> bool:
    target = batch.cache / row
    log = batch.cache / ".logs" / f"{row}.log"
    started = time.monotonic()
    with tempfile.TemporaryDirectory(
        prefix=".record.", dir=batch.cache
    ) as stage:
        staged = Path(stage) / "cache"
        command = corpus_command(
            batch.oracle, batch.recording(), str(staged), row, requested
        )
        with log.open("w", encoding="utf-8") as output:
            status = streamed(
                *command, stdout=output, stderr=STDOUT, env=batch.environment
            )
            if status != 0:
                _ = output.write(oracle_exit(status))
        seconds = round(time.monotonic() - started)
        frames = (
            batch.cache_check(staged, row, requested, log=log)
            if status == 0
            else None
        )
        published = frames is not None
        if published:
            publish(staged / row, target)
            print(recorded(row, frames, seconds), flush=True)
    if not published:
        print(failed(row, seconds, str(log)), flush=True)
    return published


def cache_reader(environment: Mapping[str, str]) -> FrozenList[str]:
    artifacts = Path(environment.get("CARGO_TARGET_DIR") or ROOT / "target")
    if checker := environment.get("SM_TOOLS"):
        return FrozenList((checker, "cache-check"))
    _ = streamed(
        *build_command(str(ROOT / "Cargo.toml"), str(artifacts)),
        check=True,
        env=environment,
    )
    return FrozenList((str(artifacts / "verify/cache-check"),))


def missing_input(bundle: Path, rom: Path) -> str | None:
    for part in BUNDLE_PARTS:
        if not (bundle / part).is_dir():
            return missing_bundle_part(str(bundle / part))
    return None if rom.is_file() else missing_rom(str(rom))


def reader_refusal(
    checker: FrozenList[str], lock: Path, environment: Mapping[str, str]
) -> str | None:
    executable, *_ = checker
    if which(executable, path=environment.get("PATH")) is None:
        return reader_unavailable(executable)
    listed = output(
        *lock_rows_command(checker, str(lock)),
        env=environment,
        capture_stderr=False,
    )
    encoding = "utf-8" if sys.flags.utf8_mode else "locale"
    with TextIOWrapper(BytesIO(listed.stdout), encoding=encoding) as stdout:
        if not lists_lock_rows(listed.returncode, stdout.read()):
            return no_lock_rows(executable)
    return None


def record_rows(
    arguments: Sequence[str],
    rows: Sequence[str],
    environment: Mapping[str, str],
) -> int:
    bundle, rom, cache = (Path(argument) for argument in arguments[1:4])
    lock = Path(
        environment.get("SM_LOCK") or ROOT / "scenarios/locks/lsnes.toml"
    )
    checker = cache_reader(environment)
    if refusal := reader_refusal(checker, lock, environment):
        print(refusal, file=sys.stderr)
        return 2
    oracle = FrozenList(
        shlex.split(
            environment.get("ORACLE") or str(ROOT / "target/verify/oracle")
        )
    )
    work = Batch(bundle, rom, cache, lock, oracle, checker, environment)
    with ThreadPoolExecutor(max_workers=int(jobs_of(arguments))) as workers:
        done = FrozenList(workers.map(functools.partial(record, work), rows))
    return 0 if all(done) else 1


def batch(
    arguments: Sequence[str], stdin: TextIO, environment: Mapping[str, str]
) -> int:
    if not usable_arguments(arguments):
        print(USAGE, file=sys.stderr)
        return 2
    jobs = jobs_of(arguments)
    if not POSITIVE.fullmatch(jobs):
        print(JOBS_REFUSAL, file=sys.stderr)
        return 2
    rows_file, *paths = arguments[:JOBS_ARGUMENT]
    bundle, rom, cache = (Path(path) for path in paths)
    if missing := missing_input(bundle, rom):
        print(missing, file=sys.stderr)
        return 1
    (cache / ".logs").mkdir(parents=True, exist_ok=True)
    (cache / ".locks").mkdir(exist_ok=True)
    source = (
        stdin.read()
        if rows_file == STANDARD_INPUT
        else Path(rows_file).read_text(encoding="utf-8")
    )
    rows = rows_of(source)
    if not rows:
        return 0
    return record_rows(arguments, rows, environment)
