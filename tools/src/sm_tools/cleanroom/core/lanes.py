import re
from typing import Final, final
lazy from collections.abc import Mapping

from std.collections import FrozenOrderedDict
from std.record import record

PLAIN_NAME: Final = re.compile(r"[a-z0-9]([a-z0-9-]*[a-z0-9])?")
REFUSED: Final = "; nothing applied"
ISOLATED_GIT: Final = FrozenOrderedDict({
    "GIT_ATTR_NOSYSTEM": "1",
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_NO_REPLACE_OBJECTS": "1",
})
NO_ATTRIBUTES: Final = ("-c", "core.attributesFile=/dev/null")
ISOLATED_CONFIG: Final = (
    *NO_ATTRIBUTES,
    "-c",
    "core.hooksPath=/dev/null",
    "-c",
    "core.fsmonitor=false",
    "-c",
    "protocol.allow=never",
    "-c",
    "user.name=cleanroom",
    "-c",
    "user.email=cleanroom@invalid",
    "-c",
    "commit.gpgsign=false",
)


@final
@record
class Refusal:
    text: str


def name_refusal(name: str) -> Refusal | None:
    if not PLAIN_NAME.fullmatch(name):
        return Refusal(
            text=f"{name}: a name is lowercase letters, digits and inner dashes"
        )
    if name == "types":
        return Refusal(text="types is the shared crate's folder, not a domain")
    return None


def home_refusal(root: str, *, home: str | None) -> Refusal | None:
    inside = home is not None and (root == home or root.startswith(f"{home}/"))
    if inside:
        return Refusal(
            text=f"{root} is in the home, where host tools run git in the repositories they find; set CLEANROOM_ROOT outside it"
        )
    return None


def host_environment(environment: Mapping[str, str]) -> Mapping[str, str]:
    return FrozenOrderedDict({**environment, "GIT_ATTR_NOSYSTEM": "1"})


def isolated_environment(environment: Mapping[str, str]) -> Mapping[str, str]:
    kept = FrozenOrderedDict(
        (name, value)
        for name, value in environment.items()
        if not name.startswith("GIT_")
    )
    return FrozenOrderedDict({**kept, **ISOLATED_GIT})


def git_breach_refusal(breaches: str) -> Refusal | None:
    if not breaches:
        return None
    return Refusal(
        text=f"the export's .git holds what no session's git leaves:\n{breaches}"
    )
