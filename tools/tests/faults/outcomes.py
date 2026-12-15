from sys import executable
from typing import Final, final
lazy from pathlib import Path

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    ReadableMapping,
)
from std.record import record


def outcome(status: str, case: str = "audio/example") -> str:
    difference = (
        'cut = 3\nfield = "audio.reply0"\n' if status == "difference" else ""
    )
    return (
        f'format = 1\n[[cases]]\nid = "{case}"\nobservation_sha256 = "original"\n'
        f'[cases.outcome]\nstatus = "{status}"\n{difference}'
        "[cases.counts]\ncuts = 3\nrestorations = 2\n"
    )


@final
class Log[Entry]:
    def __init__(self) -> None:
        self._entries = FrozenList[Entry]()

    def add(self, entry: Entry) -> None:
        self._entries = FrozenList((*self._entries, entry))

    @property
    def entries(self) -> FrozenList[Entry]:
        return self._entries


def bare_refusal(error: ValueError) -> bool:
    return type(error) is ValueError


@final
@record
class ReplayFixture:
    by_call: FrozenList[tuple[int, str]] = FrozenList()
    wait_for_last: bool = False
    edit: tuple[int, Path] | None = None


DEFAULT_FIXTURE: Final = ReplayFixture()
NO_SELECTORS: Final = FrozenOrderedDict[str, tuple[int, str]]()


def replay_bin(
    binary: Path,
    *,
    calls: Path,
    default: tuple[int, str] = (0, ""),
    by_selector: ReadableMapping[str, tuple[int, str]] = NO_SELECTORS,
    fixture: ReplayFixture = DEFAULT_FIXTURE,
) -> Path:
    change_at, changed = fixture.edit or (0, Path())
    file = str(changed) if change_at else ""
    action = rf"""#!{executable}
from os import environ, getpid, kill
from pathlib import Path
from resource import RLIMIT_CORE, setrlimit
from sys import argv, stderr, stdout
from time import monotonic, sleep

assert argv[1] == "run" and "--case" in argv
calls = Path({str(calls)!r})
selector = environ.get("GAMMA_ACTIVE", "")
by_call = ({", ".join(repr(pair) for pair in fixture.by_call)}{"," if fixture.by_call else ""})
index = len(calls.read_text().splitlines()) if by_call and calls.exists() else 0
with calls.open("a") as seen:
    _ = seen.write(selector + "\n")
number, file = {(change_at, file)!r}
if file and index + 1 == number:
    _ = Path(file).write_text("changed")
last = calls.with_suffix(".last")
if {fixture.wait_for_last!r} and selector == "1":
    deadline = monotonic() + 5
    while not last.exists() and monotonic() < deadline:
        sleep(0.01)
    assert last.exists()
if {fixture.wait_for_last!r} and selector == "4":
    last.touch()
by_selector = {{{", ".join(f"{key!r}: {value!r}" for key, value in by_selector.items())}}}
status, receipt = by_call[index] if by_call else by_selector.get(selector, {default!r})
print(receipt, end="", file=stderr if status else stdout, flush=True)
if status < 0:
    setrlimit(RLIMIT_CORE, (0, 0))
    kill(getpid(), -status)
raise SystemExit(status)
"""
    _ = binary.write_text(action, encoding="utf-8")
    binary.chmod(0o755)
    return binary
