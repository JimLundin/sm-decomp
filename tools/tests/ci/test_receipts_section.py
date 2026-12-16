from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import ReadableSequence

from sm_tools.ci.core.codebase import NO_RECEIPTS, receipts_markdown
from sm_tools.ci.shell.codebase import (
    DOCUMENT_HEADING,
    read_receipts,
    sections,
    written,
)
from sm_tools.core.engine_runner import Receipt, Result
from sm_tools.repository.core.data import ReceiptResult, RunnerReceipt
from sm_tools.shell.checkout import ROOT

REVISION: Final = "0123456789abcdef0123456789abcdef01234567"
COMMIT: Final = f"https://github.com/JimLundin/sm-decomp/commit/{REVISION}"
PASSED: Final = FrozenList((ReceiptResult(name="all", outcome="passed"),))


def receipt(
    selection: str,
    jobs: ReadableSequence[ReceiptResult] = PASSED,
    builds: ReadableSequence[ReceiptResult] = PASSED,
) -> RunnerReceipt:
    passed = bool(jobs) and all(
        result.outcome == "passed" for result in (*builds, *jobs)
    )
    return RunnerReceipt(
        revision=REVISION,
        selection=selection,
        passed=passed,
        inputs=FrozenOrderedDict[str, str](),
        build=FrozenList(builds),
        job=FrozenList(jobs),
    )


def test_each_selection_is_a_row_with_its_linked_revision() -> None:
    markdown = receipts_markdown(
        FrozenList((receipt("played"), receipt("baseline")))
    )

    rows = FrozenList(
        line for line in markdown.splitlines() if line.startswith("| ")
    )
    assert rows[2:] == FrozenList(
        f"| {selection} | [`0123456789ab`]({COMMIT}) | 1 of 1 | 1 of 1 | passed |"
        for selection in ("baseline", "played")
    )


def test_a_failed_selection_names_what_did_not_pass() -> None:
    failed = receipt(
        "case",
        jobs=FrozenList((
            ReceiptResult(name="first|case", outcome="failed"),
            ReceiptResult(name="second", outcome="passed"),
            ReceiptResult(name="third", outcome="incomplete"),
        )),
    )

    markdown = receipts_markdown(FrozenList((failed,)))

    assert (
        "| 1 of 1 | 1 of 3 | **failed**: first\\|case failed, third incomplete |"
        in markdown
    )
    assert receipts_markdown(
        FrozenList((receipt("none", jobs=FrozenList()),))
    ).endswith("| 1 of 1 | 0 of 0 | **failed**: no jobs |\n")


def test_no_receipts_says_so() -> None:
    assert receipts_markdown(FrozenList()).endswith(NO_RECEIPTS)
    assert read_receipts(None) == FrozenList()


def test_the_section_reads_what_the_runner_writes(tmp_path: Path) -> None:
    written = Receipt(
        revision=REVISION,
        selection="played",
        inputs=FrozenOrderedDict((("rom_sha256", "ab"),)),
        builds=FrozenList((
            Result(name="app", outcome="passed", receipts=FrozenList(("cd",))),
        )),
        jobs=FrozenList((Result(name="chain", outcome="failed"),)),
    )
    _ = (tmp_path / "played.toml").write_text(written.toml(), encoding="utf-8")
    (tmp_path / "played.details").mkdir()

    (receipt,) = read_receipts(tmp_path)
    assert receipt.revision == REVISION
    assert receipt.selection == "played"
    assert not receipt.passed
    assert receipt.inputs == FrozenOrderedDict.of({"rom_sha256": "ab"})
    (built,) = receipt.build
    assert (built.name, built.outcome, FrozenList(built.receipts)) == (
        "app",
        "passed",
        ("cd",),
    )
    (job,) = receipt.job
    assert (job.name, job.outcome, FrozenList(job.receipts)) == (
        "chain",
        "failed",
        (),
    )


def test_the_document_and_the_page_hold_the_same_sections(
    tmp_path: Path,
) -> None:
    report = sections(ROOT, None, trend=())

    written(tmp_path, report, tree='{"tree":{}}')

    document = (tmp_path / "report.md").read_text(encoding="utf-8")
    page = (tmp_path / "index.html").read_text(encoding="utf-8")
    assert document == DOCUMENT_HEADING + report.markdown
    for heading in (
        "Trend over main",
        "Movie timeline",
        "By stretch",
        "What the played runs take from the records",
        "Runner receipts",
    ):
        assert f"### {heading}\n" in document
    assert report.replay in page
    assert "<h3>Trend over main</h3>" in page
    assert "<h3>Runner receipts</h3>" in page
    assert '<script type="application/json" id="repository">{"tree":{}}' in page
    assert document.index("### Movie timeline") < document.index(
        "### By stretch"
    )
