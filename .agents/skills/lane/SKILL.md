---
name: lane
description: Start here for any sm-decomp task in the repository. Covers the worktree, commit rules, how to prove a change, guardrails, the report and handoff, and (for the root) landing.
---

# Work a lane

You were given one bounded task, a branch and a base by the root. You commit on your branch and
push only it; the root lands it. Follow [AGENTS.md](../../../AGENTS.md#start-by-task)
for startup reading. Engineering tasks do not load the round procedure unless they change it.

## Set up

1. Make the worktree with the base and the issue your brief names, one `--issue` per issue the
   lane works on:

   ```sh
   git fetch -q origin
   uv run --locked --project tools worktree add <branch> <path> <base> --issue N
   ```

   Before it makes the worktree, it claims each issue through the `home` CLI: it moves the issue
   to in-progress on the board and assigns it to you
   ([PROCESS](../../../docs/cleanroom/PROCESS.md#work-items)). A line `CLAIM FAILED` names the
   issue, home's reason and the commands to claim it by hand, and add stops. When home refused
   because a blocker is still open, report it to the root; otherwise run the commands, then run
   add again. A landing or other lane no issue owns passes `--no-issue` instead.

   It hard-links the build state of the seed, one worktree at $TEMP/sm-seed built at main, so
   your first build compiles only what your base changes since the seed, and your `target/` costs
   disk only for what you rebuild. Without a seed it says so and your first build is cold. It
   dates your tracked files 2000-01-01; that is how unchanged ones stay built.
2. Done when `git log -1` shows your base, `git status` is clean and `worktree status` shows your
   branch with its issues.

## Your role

[PROCESS](../../../docs/cleanroom/PROCESS.md#roles) names the roles of a clean-room round. Load the
role skill your brief names. For engineering work, follow the task route in AGENTS.

## Commit rules

- One coherent change per commit. Its title starts with the domain or area it changes
  (`samus-movement:`, `verify:`, `process:`), says in at most about 100 characters what is true
  afterwards, and ends with its kind: `[exact]` (behaviour unchanged) or `(behaviour: <what>)`.
  The detail goes in the body.
- Your commits land on `main` as they are. Before handing the branch over, drop or fold in
  work-in-progress and notes commits, so each commit is one coherent change.
- For Rust changes, follow [Rust style](../../../docs/architecture/PRINCIPLES.md#rust-style).
- A difference from the original is fixed, or listed in `docs/LEGACY.md` in the same commit.
- UTF-8 and LF. Data goes in .toml or .rs, never JSON.
- ROM-derived bytes (inputs, seeds, records, dumps) stay in encrypted ci-data bundles. Logs and
  commits carry ids, frames, field names and hashes only. Copy hashes from `git log` output.

## Prove it

- Each check runs once (MODEL §1 decision 39), and the full proof runs at landing, on the
  combined tree. A lane runs only the narrow checks its change touches, from the top of its
  worktree:

  ```sh
  gate() { uv run --frozen -q --project "$STANDARDS/checks" python -I -m checks gate "$@"; }
  gate rust step --affected --checks=format,lint,test,workflows,doc-links .
  gate rust step --checks=format,lint,test,workflows,doc-links --suite=NAME .
  uv run --locked --project tools prereview origin/main
  ```

  `--affected` runs nothing: it names the packages and suites without a pass. `--suite=NAME`
  runs the named checks, where a package with a recorded pass prints `passed (recorded)`, and
  that one suite; `--checks= --suite=NAME` runs the suite alone. Run each affected suite this
  way. Run the Python gate (`gate python step tools`) when `tools/`
  changed, and run the affected crates' tests and replay cases below. Run played runs or faults only
  when the change touches them. Every lane also runs:
  - prereview against its base, which takes seconds and holds spec and decode lines to 100
    columns;
  - when it changes `crates/game` or `crates/clean/types`, the `game-boundary` and `mechanisms`
    suites, which take seconds. Game holds only its platform, and every module of `types` is in
    the shared-mechanism list
    ([PROCESS](../../../docs/cleanroom/PROCESS.md#one-engine-built-from-shared-mechanisms));
  - when it changes `crates/clean`, `crates/game` or `crates/verify`, the `design` suite, which
    takes seconds. Its measures of the engine's shape only shrink
    ([MODEL §1 decision 45](../../../docs/architecture/MODEL.md#1-the-goal-and-what-is-exact));
  - each required witness whose code reads an item the lane changed. The witnesses are the
    names in `crates/verify/required-witnesses.toml`; one lives in the module its name gives
    (`replay::movement_touchdown::tests::…` in `crates/verify/src/replay/movement_touchdown`).
    Grep those modules for each type, field and function the lane changed, for example
    `grep -rlw World crates/verify/src/replay`, and run each match by its exact name:
    `uv run --locked --project tools run witnesses NAME`. The tool takes
    one name, or none for all of them. `--affected` names only the whole replay suite here.

  `worktree add` fetches the checkout for `$STANDARDS`, pinned in `tools/pyproject.toml`.
  A stacked branch runs prereview against the branch it builds on. A gated lane hands its
  narrow-proved head to the gate, takes the fixes in and runs the checks those fixes touch.
- The landing runs the full proof: the Rust runner's format, lint and test units of each package,
  the workflow and doc-link units, then the suites of `checks.toml` (the shared Rust
  comment check, dependency, crate, copy, literal, game-boundary, design, mechanism, clean-room
  and progress report checks, the planted faults' manifest, the adjusted
  vectors, the engine's size, the replay baseline with its required played witnesses, the
  content tests and the full fault run), and the Python runner. Each pass is a note on
  refs/notes/checks, so a unit whose inputs haven't changed prints `passed (recorded)`, and CI
  reuses the pass. The ROM suites' runners read the installed replay data themselves
  ([BUILDING](../../../docs/BUILDING.md)).
- Hand the branch over as it is when `git merge-tree --write-tree origin/main HEAD` exits 0: the
  landing picks it onto `main`. Rebase only to resolve a conflict it names, then run the narrow
  checks again.
- Tests: `cargo test -p <crate>... [-- <libtest args>]` runs the named crates' tests. The replay
  tests execute recorded cases, so build them optimised with `CARGO_PROFILE_TEST_OPT_LEVEL=3`.
- Behaviour: run the affected indexed cases; the landing runs the complete required replay
  baseline as [STATUS](../../../docs/STATUS.md) shows. Local acceptance and CI use the same runner.
  Compare case outcomes, declared fields/outputs, null evidence and checkpoint continuations;
  an expected Unsupported result is a held boundary, never a passing behaviour case.
- Iterate on the narrowest test from the nearest saved checkpoint. Record the tested commit
  and the local acceptance results. If a required case or witness needs hosted fixtures, run
  that target in CI (`gh workflow run ci.yml --ref <branch> -f target=<case or test>`) and
  include the run ID in the handoff.
- A new check must catch a deliberate one-line bug: apply the mutant locally, confirm the check
  fails, revert. Never commit the mutant.
- **Fixing a failure.** Reproduce the exact failure (the same command, row, frame and field)
  before a second fix attempt. Never stack speculative fixes: revert one that didn't fix it
  before trying the next. The regression test asserts the property that was reported, not the
  mechanism of the fix.

For a replay difference, start at the first differing cut and field. The integrator checks the
adapter and replay wiring. The observer resolves a spec gap from the records, and a confined
implementer fixes model behaviour against the approved spec. Record any retained difference
under the commit rules above.

## Guardrails and traps

- The root alone updates `main` and publishes `land/*` branches. Its
  landing removes a lane's worktree and branches once all its commits are on `main`. Never run `git
  stash` or change the shared git config.
- Kill only processes you started, by PID. Delete your own build outputs.
- The root alone uploads to ci-data and posts to issues. Claiming the issue you work on is the
  one exception, and `worktree add --issue` does it.
- `gh` can hang: wrap a short `gh` query in `timeout 120`.
- Don't block on long work. Run builds, the runners, replays and `gh run watch` in the background
  (the shell tool's background mode): the harness notifies you when the command exits. For "wait
  until X", run one background `until <check>; do sleep 30; done` covering success and failure
  (and a log line, a finished run or an exited PID). Never `sleep` in the foreground or poll in a
  foreground loop. A foreground command at the 10-minute cap is a sign the wait belongs in the
  background.
- Other lanes fetch in the shared clone, so branches move while you work. Compare explicit hashes.
- ORACLE §8 lists the oracle's pitfalls.

## Resources

- Keep about 30 GB of disk free (`df -h .`). Delete `target/` only for a finished or abandoned
  lane; the landing removes a landed lane's worktree with its `target/`. For warm builds,
  set `TEMP` to a folder on the same disk file system as your worktrees
  ([BUILDING](../../../docs/BUILDING.md#setting-up-on-linux)), so the seed's hard links work.
- The seed is the one shared build state, about one lane's size. The root refreshes it at main
  with `uv run --locked --project tools worktree seed` when no lane is being set up and
  no lane's tests are running. Artifacts a refresh replaces stay on disk while a lane still links
  them, so remove finished lanes. Never point two worktrees at one target directory: cargo judges
  freshness by each worktree's source times, so one lane can run what the other built.
- Never judge liveness by file age or wipe a shared scratch folder.
- GitHub Free runs 20 jobs at once across all repositories. Push a head once and let its CI finish
  unless you are fixing its failure: a new commit cancels the running checks.

## Report and hand off

Send the root a report per batch of about 5 commits. Lead with the result in one sentence, then:

```
Branch <branch>, based on <base hash>. Checked <tip hash>.
Turnaround <start> → <hand-off> (<minutes>) for each completed step.
<hash> <title>        (one line per commit, oldest first, from git log)
```

- **Evidence:** each narrow check you ran, per case and scope, with its numbers before and after
  (outcome, compared observations, null baseline, first differing cut), and any mutant result.
  The full proof is the landing's.
- **Needs from the root:** a bundle path and SHA-256 to upload, or a decision with its options.
- **Found:** bugs, spec gaps, stale data, anything a teammate's work hit. Keep what you couldn't run
  under "Not run", with the reason. Every number comes from output you saw.

At completion, transfer or a context change, use [handoff](../handoff/SKILL.md).
Link the batch report and its receipts where they already contain the proof.

## Close the lane

Send the root your branch, its tip and your worktree's path. The landing removes them once your
commits are on `main`. Name the consumer of anything else you leave.

## Land (root only)

The root follows [Landing](../root/SKILL.md#landing). Lanes hand off their branch and evidence.
