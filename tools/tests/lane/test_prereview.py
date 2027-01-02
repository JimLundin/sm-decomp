from pathlib import PurePosixPath
from sys import executable
from typing import Final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList
from std.result import Ok

from sm_tools.core.lane.prereview import Added, added_lines, line_findings
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.lane.prereview import findings

LONG: Final = "word " * 25
FIXTURE: Final = FrozenList(
    "-c",
    "user.name=fixture",
    "-c",
    "user.email=fixture@invalid",
)


def test_a_dash_is_refused() -> None:
    assert line_findings("one — two", where="a.md:1") == ("a.md:1: a dash",)
    assert line_findings("1\u20132", where="a.md:1") == ("a.md:1: a dash",)
    assert line_findings("a plain - hyphen", where="a.md:1") == ()


def test_a_line_over_100_columns_is_refused() -> None:
    assert line_findings("x" * 100, where="a.md:3") == ()
    assert line_findings("x" * 101, where="a.md:3") == (
        "a.md:3: 101 columns, over 100",
    )


def test_table_rows_and_link_only_lines_may_be_long() -> None:
    url = "https://example.invalid/" + "x" * 100
    lines = (
        f"| {LONG} | {LONG} |",
        f"[{LONG}]({url})",
        f"- [{LONG}](../{'x' * 100}.md).",
        url,
        f"<{url}>",
        f"[ref]: {url}",
    )
    assert not any(line_findings(line, where="a.md:1") for line in lines)
    for prefix in ("See ", "# ", "> "):
        assert (
            len(line_findings(f"{prefix}[{LONG}]({url})", where="a.md:1")) == 1
        )


def test_only_added_lines_are_read_with_their_new_numbers() -> None:
    diff = (
        "diff --git a/d.md b/d.md\n--- a/d.md\n+++ b/d.md\n@@ -3,0 +4,2 @@\n"
        "+four\n+five\n@@ -9 +11 @@\n-old\n+eleven\n"
    )
    assert FrozenList.of(added_lines(diff)) == (
        Added(path=PurePosixPath("d.md"), number=4, line="four"),
        Added(path=PurePosixPath("d.md"), number=5, line="five"),
        Added(path=PurePosixPath("d.md"), number=11, line="eleven"),
    )


def test_an_added_line_that_looks_like_a_header_is_an_added_line() -> None:
    diff = (
        "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -3 +3,2 @@ fn a() {\n"
        "-old\n+new\n++++ looks like a header\ndiff --git a/gone.rs b/gone.rs\n"
        "--- a/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n"
    )
    assert FrozenList.of(added_lines(diff)) == (
        Added(path=PurePosixPath("a.rs"), number=3, line="new"),
        Added(
            path=PurePosixPath("a.rs"), number=4, line="+++ looks like a header"
        ),
    )


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    (tmp_path / "docs").mkdir()
    _ = (tmp_path / "docs/a.md").write_text(
        f"Old {LONG}{LONG}line — kept.\nRun it.\n"
    )
    git(str(tmp_path), "init", "-q", "-b", "main").check_returncode()
    commit(tmp_path, "base: an invented tree")
    git(str(tmp_path), "checkout", "-q", "-b", "lane").check_returncode()
    return tmp_path


def commit(repo: Path, message: str) -> None:
    git(str(repo), "add", "-A").check_returncode()
    committed = git(
        str(repo), *FIXTURE, "commit", "-q", "--allow-empty", "-m", message
    )
    committed.check_returncode()


def append(path: Path, text: str) -> None:
    _ = path.write_text(
        path.read_text(encoding="utf-8") + text, encoding="utf-8"
    )


def test_what_main_holds_is_not_the_branch_s_finding(repo: Path) -> None:
    commit(repo, "lane: nothing changes [exact]")
    assert findings(repo, "main") == Ok(())


def test_the_branch_s_changed_lines_are_refused(repo: Path) -> None:
    append(repo / "docs/a.md", f"New {LONG}{LONG}\n")
    commit(repo, "lane: a title [exact]")
    _ = (repo / "docs/new.md").write_text("Untracked \u2013 range.\n")
    found = findings(repo, "main")
    assert isinstance(found, Ok)
    assert sorted(found.value) == sorted((
        "docs/a.md:3: 254 columns, over 100",
        "docs/new.md:1: a dash",
    ))


def test_a_renamed_file_counts_only_its_edited_lines(repo: Path) -> None:
    _ = (repo / "docs/a.md").rename(repo / "docs/moved.md")
    append(repo / "docs/moved.md", f"New {LONG}{LONG}\n")
    commit(repo, "lane: a.md moves [exact]")
    assert findings(repo, "main") == Ok((
        "docs/moved.md:3: 254 columns, over 100",
    ))


def test_long_lines_in_code_blocks_and_front_matter_may_stay(
    repo: Path,
) -> None:
    _ = (repo / "docs/c.md").write_text(
        f"---\ndescription: {LONG}{LONG}\n---\n```\n{LONG}{LONG}\n```\n{LONG}{LONG}\n"
    )
    commit(repo, "lane: c.md [exact]")
    assert findings(repo, "main") == Ok(("docs/c.md:7: 250 columns, over 100",))


def test_a_git_failure_is_a_clear_error(repo: Path) -> None:
    command = "from sm_tools.shell.interfaces.lane.prereview import main; raise SystemExit(main())"
    checked = output(executable, "-c", command, "no-such-base", cwd=repo)

    assert checked.returncode == 2
