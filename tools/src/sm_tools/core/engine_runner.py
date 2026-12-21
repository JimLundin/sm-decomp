from hashlib import sha256
from json import dumps
from typing import Final, Literal, NewType, TypeIs, assert_never, final
lazy from collections.abc import Iterator
lazy from pathlib import PurePath, PurePosixPath

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    ReadableSequence,
    grouped,
)
from std.record import record
from std.result import Err, Ok
lazy import std.result

SHOWN_FAILURES: Final = 5
FAILURE_WIDTH: Final = 1200

CargoPackageId = NewType("CargoPackageId", str)

type CargoKind = Literal["lib", "bin", "test", "example", "bench"]
CARGO_KINDS: Final = FrozenOrderedSet[CargoKind]((
    "lib",
    "bin",
    "test",
    "example",
    "bench",
))


@final
@record
class CargoTarget:
    package_id: CargoPackageId
    name: str
    kind: CargoKind
    test: bool


@final
@record
class Artifact:
    target: CargoTarget
    executable: str


@final
@record
class BuildError:
    message: str
    file: PurePosixPath | None = None
    start: int | None = None
    line: int | None = None


@final
@record
class Unselected:
    target: str
    found: int


def executable(
    report: ReadableSequence[Artifact | BuildError], target: CargoTarget
) -> std.result.Result[str, Unselected]:
    match matches := FrozenList(
        row.executable
        for row in report
        if isinstance(row, Artifact) and target == row.target
    ):
        case (found,):
            return Ok(found)
        case _:
            return Err(Unselected(target=target.name, found=len(matches)))


@final
@record
class BuildContext:
    checkout: PurePath
    target_dir: PurePath
    profile: Literal["test", "verify"]
    features: FrozenList[str] = FrozenList()
    rustflags: FrozenList[str] | None = None
    cargo: str = "cargo"
    default_features: bool = True


@final
@record
class BuildRequest:
    context: BuildContext
    target: CargoTarget


@final
@record
class BuildGroup:
    context: BuildContext
    targets: FrozenList[CargoTarget]

    def command(self) -> FrozenList[str]:
        context = self.context
        test = next(target.test for target in self.targets)
        packages = FrozenOrderedSet(
            target.package_id for target in self.targets
        )
        selectors = FrozenOrderedSet(
            selector(target) for target in self.targets
        )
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

    def identity(
        self, inherited_flags: ReadableSequence[tuple[str, str]]
    ) -> str:
        context = self.context
        fingerprint = dumps((
            str(context.checkout),
            str(context.target_dir),
            context.profile,
            context.features,
            context.default_features,
            context.rustflags,
            context.cargo,
            None
            if context.rustflags is not None
            else FrozenList(inherited_flags),
            FrozenList(
                (target.package_id, target.kind, target.name, target.test)
                for target in self.targets
            ),
        ))
        return f"{context.profile}:{sha256(fingerprint.encode()).hexdigest()}"


def is_cargo_kind(kind: str) -> TypeIs[CargoKind]:
    return kind in CARGO_KINDS


def selector(target: CargoTarget) -> FrozenList[str]:
    match target.kind:
        case "lib":
            return FrozenList(("--lib",))
        case "bin" | "test" | "example" | "bench":
            return FrozenList((f"--{target.kind}", target.name))
        case _:
            assert_never(target.kind)


def group_key(row: BuildRequest) -> tuple[BuildContext, bool]:
    return row.context, row.target.test


def build_groups(
    requests: ReadableSequence[BuildRequest],
) -> Iterator[BuildGroup]:
    groups = grouped(requests, by=group_key)
    for (context, _), found in groups.items():
        yield BuildGroup(
            context=context,
            targets=FrozenList(
                FrozenOrderedSet(request.target for request in found)
            ),
        )


type Outcome = Literal["passed", "failed", "incomplete"]


@final
@record
class Result:
    name: str
    outcome: Outcome
    receipts: FrozenList[str] = FrozenList()


@final
@record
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
        return "\n".join((
            f"revision = {quote(self.revision)}",
            f"selection = {quote(self.selection)}",
            f"passed = {str(self.passed).lower()}",
            "",
            "[inputs]",
            *(
                f"{quote(key)} = {quote(value)}"
                for key, value in self.inputs.items()
            ),
            *self.result_lines(),
            "",
        ))

    def result_lines(self) -> Iterator[str]:
        for key, results in (("build", self.builds), ("job", self.jobs)):
            for result in results:
                digests = ", ".join(quote(value) for value in result.receipts)
                yield from (
                    "",
                    f"[[{key}]]",
                    f"name = {quote(result.name)}",
                    f"outcome = {quote(result.outcome)}",
                    f"receipts = [{digests}]",
                )


def timing(subject: str, *, seconds: float) -> str:
    return f"TIMING {subject} seconds={seconds:.6f}"


def failed_line(failures: ReadableSequence[str]) -> str:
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
    return dumps(value, ensure_ascii=False).replace("\x7f", r"\u007f")
