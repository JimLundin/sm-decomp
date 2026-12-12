import hashlib
import json
from dataclasses import dataclass, field
from typing import Literal
lazy from collections.abc import Sequence
lazy from pathlib import PurePath

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    grouped,
)
from std.record import record
from std.result import Err, Ok
lazy import std.result

SHOWN_FAILURES = 5
FAILURE_WIDTH = 1200


@dataclass(frozen=True, slots=True)
class CargoTarget:
    package_id: str
    name: str
    kind: str
    test: bool


@dataclass(frozen=True, slots=True)
class Artifact:
    target: CargoTarget
    executable: str


@dataclass(frozen=True, slots=True)
class BuildError:
    message: str
    file: str | None = None
    start: int | None = None
    line: int | None = None


class ArtifactSelectionError(ValueError):
    def __init__(self, message: str) -> None:
        super().__init__(message)


@record
class Unselected:
    target: str
    found: int

    @property
    def message(self) -> str:
        return f"cargo reported {self.found} executables for {self.target}"


def executable(
    report: Sequence[Artifact | BuildError], target: CargoTarget
) -> std.result.Result[str, Unselected]:
    matches = FrozenList(
        row.executable
        for row in report
        if isinstance(row, Artifact) and target == row.target
    )
    match matches:
        case (found,):
            return Ok(found)
        case _:
            return Err(Unselected(target=target.name, found=len(matches)))


@dataclass(frozen=True, slots=True)
class BuildContext:
    checkout: PurePath
    target_dir: PurePath
    profile: str
    features: FrozenList[str] = field(default_factory=FrozenList)
    rustflags: FrozenList[str] | None = None
    cargo: str = "cargo"
    default_features: bool = field(default=True, kw_only=True)


@dataclass(frozen=True, slots=True)
class BuildRequest:
    context: BuildContext
    target: CargoTarget


@dataclass(frozen=True, slots=True)
class BuildGroup:
    context: BuildContext
    targets: FrozenList[CargoTarget]

    def command(self) -> FrozenList[str]:
        context = self.context
        test = next(target.test for target in self.targets)
        packages = dict.fromkeys(target.package_id for target in self.targets)
        selectors = dict.fromkeys(selector(target) for target in self.targets)
        return FrozenList((
            context.cargo,
            *(("test", "--no-run") if test else ("build",)),
            "--locked",
            "--profile",
            context.profile,
            "--target-dir",
            str(context.target_dir),
            "--message-format=json-render-diagnostics",
            *(() if context.default_features else ("--no-default-features",)),
            *(word for package in packages for word in ("-p", package)),
            *(word for selected in selectors for word in selected),
            *(
                ("--features", ",".join(context.features))
                if context.features
                else ()
            ),
        ))

    def identity(self, inherited_flags: FrozenList[tuple[str, str]]) -> str:
        context = self.context
        fingerprint = json.dumps((
            str(context.checkout),
            str(context.target_dir),
            context.profile,
            list(context.features),
            context.default_features,
            list(context.rustflags) if context.rustflags is not None else None,
            context.cargo,
            None if context.rustflags is not None else list(inherited_flags),
            [
                (target.package_id, target.kind, target.name, target.test)
                for target in self.targets
            ],
        ))
        return f"{context.profile}:{hashlib.sha256(fingerprint.encode()).hexdigest()}"


def selector(target: CargoTarget) -> FrozenList[str]:
    match target.kind:
        case "lib":
            return FrozenList(("--lib",))
        case "bin" | "test" | "example" | "bench":
            return FrozenList((f"--{target.kind}", target.name))
        case _:
            message = f"unsupported executable kind: {target.kind}"
            raise ValueError(message)


def build_key(request: BuildRequest) -> tuple[BuildContext, bool]:
    return request.context, request.target.test


def build_groups(requests: Sequence[BuildRequest]) -> FrozenList[BuildGroup]:
    return FrozenList(
        BuildGroup(
            context,
            FrozenList(FrozenOrderedSet(request.target for request in found)),
        )
        for (context, _), found in grouped(requests, by=build_key).items()
    )


type Outcome = Literal["passed", "failed", "incomplete"]


@dataclass(frozen=True, slots=True)
class Result:
    name: str
    outcome: Outcome
    receipts: FrozenList[str] = field(default_factory=FrozenList)


@dataclass(frozen=True, slots=True)
class Receipt:
    revision: str
    selection: str
    inputs: FrozenOrderedDict[str, str]
    builds: FrozenList[Result]
    jobs: FrozenList[Result]

    @property
    def passed(self) -> bool:
        return bool(self.jobs) and all(
            result.outcome == "passed" for result in (*self.builds, *self.jobs)
        )

    def toml(self) -> str:
        lines = [
            f"revision = {quote(self.revision)}",
            f"selection = {quote(self.selection)}",
            f"passed = {str(self.passed).lower()}",
            "",
            "[inputs]",
            *(
                f"{quote(key)} = {quote(value)}"
                for key, value in self.inputs.items()
            ),
        ]
        for key, results in (("build", self.builds), ("job", self.jobs)):
            for result in results:
                digests = ", ".join(quote(value) for value in result.receipts)
                lines.extend((
                    "",
                    f"[[{key}]]",
                    f"name = {quote(result.name)}",
                    f"outcome = {quote(result.outcome)}",
                    f"receipts = [{digests}]",
                ))
        return "\n".join((*lines, ""))


def failed_line(failures: Sequence[str]) -> str:
    shown = FrozenList(
        failure
        if len(failure) <= FAILURE_WIDTH
        else f"{failure[: FAILURE_WIDTH - 3]}..."
        for failure in failures[:SHOWN_FAILURES]
    )
    rest = len(failures) - len(shown)
    more = f"; {rest} more" if rest else ""
    return f"Failed {len(failures)}: {'; '.join(shown)}{more}"


def quote(value: str) -> str:
    return json.dumps(value, ensure_ascii=False).replace("\x7f", r"\u007f")
