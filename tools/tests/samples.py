from pathlib import Path
from typing import Final, final

from std.codec import Toml
from std.collections import FrozenOrderedDict
from std.record import record
from std.result import raised

FIXTURES: Final = Path(__file__).parent / "fixtures"


def samples() -> FrozenOrderedDict[str, str]:
    text = (FIXTURES / "rust-samples.toml").read_text(encoding="utf-8")
    found = Toml(FrozenOrderedDict[str, str]).parse(text)
    return raised(found)


@final
@record
class Sample:
    name: str


def rust_text(source: str | Sample) -> str:
    match source:
        case Sample(name=name):
            return sample(name)
        case text:
            return text


def sample(name: str) -> str:
    match samples().get(name):
        case None:
            raise KeyError(name)
        case text:
            return text
