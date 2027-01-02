import re
from functools import reduce
from itertools import compress, count, pairwise
from operator import ne
from pathlib import PurePosixPath
from typing import Final, NamedTuple, final

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedMapping,
    OrderedSequence,
    OrderedSet,
)
from std.record import record
from std.result import Err, Ok, Result, collected

from sm_tools.core.faults.check_mutants import (
    Fault,
    Manifest,
    SourceKey,
    require_unique_anchor,
    source_path,
)
from sm_tools.core.repository.rust import RustSyntax
lazy from sm_tools.core.engine_runner import BuildError
lazy from sm_tools.core.repository.rust import RustFunction, Span

SELECTOR_VERSION: Final = "0.8.0"
SELECTOR: Final = f"cargo-gamma-rt v{SELECTOR_VERSION} []"
SELECTOR_DEPENDENCY: Final = (
    f'\n[dependencies.cargo-gamma-rt]\nversion = "={SELECTOR_VERSION}"\n'
)
ORIGINAL_ARM: Final = b"/* original */ _ => "
ARM: Final = re.compile(rb"/\* (?:fault (\d+)|original) \*/ ")


@final
@record
class Replacement:
    ordinal: int
    start: int
    before: bytes
    after: bytes


class Edit(NamedTuple):
    start: int
    end: int
    text: bytes


@final
@record
class Variant:
    ordinal: int
    function: RustFunction
    body: Span
    modified: bytes


def shared_prefix(left: bytes, *, right: bytes) -> int:
    mismatches = compress(count(), map(ne, left, right, strict=False))
    common = min(len(left), len(right))
    return next(mismatches, common)


def function_start(function: RustFunction) -> int:
    return function.span.start


def innermost(
    syntax: RustSyntax,
    *,
    left: int,
    right: int,
) -> RustFunction | None:
    return max(
        (
            function
            for function in syntax.functions
            if function.span.start <= left < function.span.end
            and right <= function.span.end
        ),
        key=function_start,
        default=None,
    )


def variant(
    source: bytes,
    *,
    syntax: RustSyntax,
    edit: Replacement,
) -> Result[Variant, ValueError]:
    prefix = shared_prefix(edit.before, right=edit.after)
    before, after = edit.before[prefix:], edit.after[prefix:]
    suffix = shared_prefix(before[::-1], right=after[::-1])
    left, right = edit.start + prefix, edit.start + len(edit.before) - suffix
    function = innermost(syntax, left=left, right=right)
    if function is None:
        return Err(
            ValueError(f"fault {edit.ordinal} must change a Rust function body")
        )
    body = function.body
    if body is None or not body.start < left <= right < body.end:
        return Err(
            ValueError(f"fault {edit.ordinal} changes the function signature")
        )
    return Ok(
        Variant(
            ordinal=edit.ordinal,
            function=function,
            body=body,
            modified=source[body.start : left]
            + after[: len(after) - suffix]
            + source[right : body.end],
        )
    )


def guarded(original: bytes, *, alternatives: OrderedSequence[bytes]) -> bytes:
    return (
        b"{ match ::gamma_rt::active() { "
        + b"\n".join(alternatives)
        + b" "
        + ORIGINAL_ARM
        + original
        + b" } }"
    )


def instrument_file(
    source: bytes,
    *,
    syntax: RustSyntax,
    replacements: OrderedSequence[Replacement],
    callers: OrderedSequence[str],
) -> Result[bytes, ValueError]:
    if syntax.has_error:
        return Err(ValueError("could not parse the original Rust source"))
    match failure := collected(
        variant(source, syntax=syntax, edit=edit) for edit in replacements
    ):
        case Ok(variants):
            return guarded_file(
                source, syntax=syntax, variants=variants, callers=callers
            )
        case _:
            return Err(failure.error)


def guarded_file(
    source: bytes,
    *,
    syntax: RustSyntax,
    variants: OrderedSequence[Variant],
    callers: OrderedSequence[str],
) -> Result[bytes, ValueError]:
    changed = FrozenOrderedDict.of_pairs(
        (found.function, found.body) for found in variants
    )
    qualifiers = FrozenList.of(
        function
        for function in syntax.functions
        if function.const is not None
        and (function.name in callers or function in changed)
    )
    found = FrozenOrderedSet.of(function.name for function in qualifiers)
    if remaining := FrozenList.of(
        caller for caller in callers if caller not in found
    ):
        listed = ", ".join(repr(caller) for caller in remaining)
        return Err(ValueError(f"missing const caller(s): [{listed}]"))
    return applied(
        source,
        edits=FrozenList(
            *(
                Edit(
                    start=function.const.start, end=function.const.end, text=b""
                )
                for function in qualifiers
                if function.const is not None
            ),
            *(
                Edit(
                    start=body.start,
                    end=body.end,
                    text=guarded(
                        source[body.start : body.end],
                        alternatives=FrozenList.of(
                            arm(alternative.ordinal)
                            + alternative.modified
                            + b","
                            for alternative in variants
                            if alternative.function == function
                        ),
                    ),
                )
                for function, body in changed.items()
            ),
        ),
    )


def applied_edit(output: bytes, edit: Edit) -> bytes:
    return output[: edit.start] + edit.text + output[edit.end :]


def applied(
    source: bytes,
    *,
    edits: OrderedSequence[Edit],
) -> Result[bytes, ValueError]:
    ordered = FrozenList.of(sorted(edits, reverse=True))
    past_end = any(edit.end > len(source) for edit in ordered[:1])
    if past_end or any(
        later.end > earlier.start for earlier, later in pairwise(ordered)
    ):
        return Err(
            ValueError("overlapping Rust function bodies or const callers")
        )
    return Ok(
        reduce(
            applied_edit,
            ordered,
            source,
        )
    )


def arm(ordinal: int) -> bytes:
    return f"/* fault {ordinal} */ {ordinal} => ".encode()


def fault_at(source: bytes, *, offset: int) -> int | None:
    arms = FrozenList.of(ARM.finditer(source, 0, offset))
    ordinal = next((found.group(1) for found in reversed(arms)), None)
    return int(ordinal) if ordinal else None


def located(error: BuildError) -> str:
    if error.file is None:
        return error.message
    return f"{error.message} ({error.file}:{error.line})"


def named_error(
    error: BuildError,
    *,
    sources: OrderedMapping[PurePosixPath, bytes],
    faults: OrderedSequence[Fault],
) -> str:
    source = sources.get(error.file) if error.file else None
    ordinal = (
        fault_at(source, offset=error.start)
        if source is not None and error.start is not None
        else None
    )
    match (
        faults[ordinal - 1 : ordinal]
        if ordinal is not None and ordinal > 0
        else ()
    ):
        case (fault,):
            return f"fault {fault.name} does not compile: {located(error)}"
        case _:
            return f"error: {located(error)}"


def source_bytes(
    files: OrderedMapping[PurePosixPath, bytes],
    *,
    path: PurePosixPath,
) -> Result[bytes, ValueError]:
    match files.get(path):
        case bytes() as found:
            return Ok(found)
        case _:
            return Err(ValueError(f"{path}: no such source"))


def source_of(
    file: SourceKey,
    *,
    files: OrderedMapping[PurePosixPath, bytes],
) -> Result[bytes, ValueError]:
    match failure := source_path(file):
        case Ok(path):
            return source_bytes(files, path=path)
        case _:
            return Err(failure.error)


def syntax_of(
    syntax: OrderedMapping[SourceKey, RustSyntax],
    *,
    file: SourceKey,
) -> Result[RustSyntax, ValueError]:
    match syntax.get(file):
        case RustSyntax() as found:
            return Ok(found)
        case _:
            return Err(ValueError(f"{file}: no parsed syntax"))


def crate_of(file: SourceKey) -> str:
    _, crate, *_ = PurePosixPath(file).parts
    return crate


def instrumented_files(loaded: Manifest) -> FrozenList[SourceKey]:
    files = FrozenOrderedSet(
        *(entry.file for entry in loaded.faults),
        *loaded.callers,
    )
    return FrozenList.of(files)


def replacement(
    entry: Fault,
    *,
    ordinal: int,
    files: OrderedMapping[PurePosixPath, bytes],
) -> Result[Replacement, ValueError]:
    match failure := source_of(entry.file, files=files):
        case Ok(source):
            anchored = require_unique_anchor(entry, source=source)
        case _:
            return Err(failure.error)
    match failure := anchored:
        case Ok(start):
            return Ok(
                Replacement(
                    ordinal=ordinal,
                    start=start,
                    before=entry.before.encode(),
                    after=entry.after.encode(),
                )
            )
        case _:
            return Err(failure.error)


def change_of(
    file: SourceKey,
    *,
    files: OrderedMapping[PurePosixPath, bytes],
    loaded: Manifest,
) -> Result[tuple[SourceKey, FrozenList[Replacement]], ValueError]:
    match failure := collected(
        replacement(entry, ordinal=ordinal, files=files)
        for ordinal, entry in loaded.select().items()
        if entry.file == file
    ):
        case Ok(replacements):
            return Ok((file, replacements))
        case _:
            return Err(failure.error)


def instrumented(
    file: SourceKey,
    *,
    replacements: OrderedSequence[Replacement],
    files: OrderedMapping[PurePosixPath, bytes],
    syntax: OrderedMapping[SourceKey, RustSyntax],
    loaded: Manifest,
) -> Result[tuple[PurePosixPath, bytes], ValueError]:
    match failure := source_of(file, files=files) & syntax_of(
        syntax, file=file
    ):
        case Ok((source, parsed)):
            callers = loaded.callers.get(file, FrozenList[str]())
            edited = instrument_file(
                source,
                syntax=parsed,
                replacements=replacements,
                callers=callers,
            )
        case _:
            return Err(failure.error)
    match failure := edited:
        case Ok(text):
            return Ok((PurePosixPath(file), text))
        case _:
            return Err(failure.error)


def cargo_manifest(
    path: PurePosixPath,
    *,
    files: OrderedMapping[PurePosixPath, bytes],
) -> Result[tuple[PurePosixPath, bytes], ValueError]:
    match failure := source_bytes(files, path=path):
        case Ok(source):
            return Ok((path, source + SELECTOR_DEPENDENCY.encode()))
        case _:
            return Err(failure.error)


def selectable_sources(
    files: OrderedMapping[PurePosixPath, bytes],
    *,
    syntax: OrderedMapping[SourceKey, RustSyntax],
    loaded: Manifest,
) -> Result[FrozenOrderedDict[PurePosixPath, bytes], ValueError]:
    match failure := collected(
        change_of(file, files=files, loaded=loaded)
        for file in instrumented_files(loaded)
    ):
        case Ok(changes):
            return selectable_tree(
                files, changes=changes, syntax=syntax, loaded=loaded
            )
        case _:
            return Err(failure.error)


def selectable_tree(
    files: OrderedMapping[PurePosixPath, bytes],
    *,
    changes: OrderedSequence[tuple[SourceKey, OrderedSequence[Replacement]]],
    syntax: OrderedMapping[SourceKey, RustSyntax],
    loaded: Manifest,
) -> Result[FrozenOrderedDict[PurePosixPath, bytes], ValueError]:
    crates = sorted(
        FrozenOrderedSet.of(crate_of(entry.file) for entry in loaded.faults)
    )
    match failure := collected(
        instrumented(
            file,
            replacements=replacements,
            files=files,
            syntax=syntax,
            loaded=loaded,
        )
        for file, replacements in changes
    ) & collected(
        cargo_manifest(
            PurePosixPath("crates") / crate / "Cargo.toml", files=files
        )
        for crate in crates
    ):
        case Ok((edited, appended)):
            return Ok(
                FrozenOrderedDict(source=files.items())
                | FrozenOrderedDict(source=edited)
                | FrozenOrderedDict(source=appended)
            )
        case _:
            return Err(failure.error)


def check_selector_dependencies(
    normal: OrderedSet[str],
    *,
    selectable: OrderedSet[str],
) -> Result[None, ValueError]:
    linked = any(package.startswith("cargo-gamma-rt v") for package in normal)
    match (
        linked,
        selectable == normal | FrozenOrderedSet(SELECTOR),
    ):
        case (True, _):
            return Err(
                ValueError("normal replay already links the fault selector")
            )
        case (False, False):
            return Err(
                ValueError(
                    "the selectable build changed another dependency or feature"
                )
            )
        case _:
            return Ok(None)
