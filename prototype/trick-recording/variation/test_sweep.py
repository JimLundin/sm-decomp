from argparse import Namespace
from pathlib import Path

import camera_case
import msgspec
import pytest
import stair_case
import sweep
from tomli_w import dumps


@pytest.mark.parametrize(
    "adapter,plan_name,invalid_first,invalid_last,hold,expected",
    [
        (camera_case, "camera", 859, 859, 44, "camera window outside recipe"),
        (stair_case, "stairs", 25, 57, 6, "stairs window outside pinned cuts"),
    ],
)
def test_list_and_run_reject_invalid_window_before_build(
    adapter,
    plan_name,
    invalid_first,
    invalid_last,
    hold,
    expected,
    tmp_path,
    monkeypatch,
    capsys,
):
    shipped = Path(__file__).with_name(f"{plan_name}.toml")
    plan = sweep.read_plan(shipped)
    _, origin, (first, stop), _, _ = sweep.case_for(plan.case)
    stock = b"0100\n" * (plan.last_cut - origin + 2)
    edited = (
        b"0100\n" * (first - origin)
        + b"0200\n" * (stop - first)
        + b"0100\n" * (plan.last_cut - stop + 2)
    )
    monkeypatch.setattr(adapter, "inputs", lambda source: (stock, edited))
    monkeypatch.setattr(sweep, "build", lambda: pytest.fail("unexpected build"))
    args = Namespace(
        plan=shipped,
        source=tmp_path,
        variant=None,
        action="list",
        jobs=1,
        tools=None,
        landing_evidence=None,
    )
    assert sweep.execute(args) == 0
    rows = capsys.readouterr().out.splitlines()
    identity = next(row.split()[1] for row in rows[1:] if int(row.split()[0]) == hold)
    args.variant = identity
    assert sweep.execute(args) == 0
    assert capsys.readouterr().out.splitlines() == [rows[0], f"{hold:4}  {identity}"]

    args.plan = tmp_path / shipped.name
    invalid = msgspec.structs.replace(
        plan, first_cut=invalid_first, last_cut=invalid_last
    )
    args.plan.write_text(dumps(msgspec.to_builtins(invalid)))
    for action in ("list", "run"):
        for selection in (None, identity):
            args.action = action
            args.variant = selection
            with pytest.raises(ValueError, match=expected):
                sweep.execute(args)
