from collections.abc import Mapping
from dataclasses import dataclass

from ordered import FrozenList, FrozenOrderedDict

@dataclass(frozen=True, slots=True)
class Comment:
    line: int

@dataclass(frozen=True, slots=True)
class Source:
    text: str
    comments: FrozenList[Comment]

def sources(
    language: str, texts: Mapping[str, str]
) -> FrozenOrderedDict[str, Source]: ...
