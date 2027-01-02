from typing import Final

import pytest
from std.collections import FrozenList

from sm_tools.core.ci.video_write import writes
from tests.samples import Sample, rust_text

CALLER: Final = "crates/game/src/production/example.rs"


@pytest.mark.parametrize(
    ("body", "kind", "field"),
    FrozenList(
        (
            "video.committed.mode7.centre = centre;",
            "assignment",
            "committed",
        ),
        (
            "let alias = &mut video; alias.memory.vram[0] |= 1;",
            "assignment",
            "memory",
        ),
        (
            "let alias = &mut (*video).memory; alias.vram.fill(0);",
            "mutable borrow",
            "memory",
        ),
        (
            "let ref mut alias = video.memory; alias.vram.fill(0);",
            "mutable alias",
            "memory",
        ),
        (
            "let Video { ref mut memory, .. } = *video;",
            "destructure",
            "memory",
        ),
        (
            Sample(name="copy_vram"),
            "mutating method",
            "memory",
        ),
        (
            Sample(name="set_layout"),
            "mutating method",
            "committed",
        ),
        (
            Sample(name="dma_channels"),
            "write access",
            "dma_mut",
        ),
        ("let access = Video::dma_parts;", "write access", "dma_parts"),
        (
            "let seeded = dma::with_snapshot(video, channels);",
            "write access",
            "with_snapshot",
        ),
    ),
)
def test_video_write_rejects_raw_publication(
    body: str | Sample,
    kind: str,
    field: str,
) -> None:
    text = rust_text(body)
    result = writes(CALLER, f"fn caller() {{\n    {text}\n}}")
    assert FrozenList.of(
        (entry.line, entry.kind, entry.field) for entry in result
    ) == FrozenList((2, kind, field))


def test_video_write_allows_shadow_writes_readers_and_encoder_calls() -> None:
    result = writes(
        CALLER,
        """
        fn caller(video: &mut Video) {
            video.batch.registers.mode7.centre = centre;
            let words = &video.memory.vram;
            let ref memory = video.memory;
            assert!(video.memory.vram.get(0).is_some());
            let channel = video.dma()[1];
            video.commit_registers();
        }
    """,
    )
    assert FrozenList.of(result) == FrozenList()


@pytest.mark.parametrize(
    "owner",
    FrozenList("exact/encode/dma.rs", "commit.rs", "production/tests.rs"),
)
def test_video_write_allows_platform_owners_and_fixtures(owner: str) -> None:
    result = writes(
        f"crates/game/src/{owner}",
        "fn write() { video.dma_mut()[0].count = 0; }",
    )
    assert FrozenList.of(result) == FrozenList()


def test_video_storage_accessor_can_return_the_borrow_but_cannot_publish() -> (
    None
):
    result = writes(
        "crates/game/src/state/video.rs",
        """
        impl Video {
            fn dma_mut(&mut self) -> &mut Dma {
                self.dma[0].count = 0;
                &mut self.dma
            }
        }
        """,
    )
    assert FrozenList.of(
        (entry.kind, entry.field) for entry in result
    ) == FrozenList(("assignment", "dma"))
