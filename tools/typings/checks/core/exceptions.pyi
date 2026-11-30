from collections.abc import Container, Sequence
from dataclasses import dataclass

from ordered import FrozenList

COMMENT: str

@dataclass(frozen=True, slots=True)
class Issue:
    path: str
    message: str
    rule: str = ""

@dataclass(frozen=True, slots=True)
class ExceptionEntry:
    path: str
    rule: str

@dataclass(frozen=True, slots=True)
class Exceptions:
    entries: FrozenList[ExceptionEntry]
    problems: FrozenList[Issue]
    def covers(self, rule: str, path: str) -> bool: ...

def load(text: str | None) -> Exceptions: ...
def validate(
    language: str,
    exceptions: Exceptions,
    files: Sequence[str],
    attributes: Container[tuple[str, str]],
) -> FrozenList[Issue]: ...
