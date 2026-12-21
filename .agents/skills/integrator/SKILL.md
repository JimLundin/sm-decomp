---
name: integrator
description: The sm-decomp integrator role. Wire an imported clean model into the engine through an adapter, prove it against the records through indexed production replay, and delete the old code it replaces. Load after the lane skill when your brief names you the integrator.
---

# Integrate a model

The model arrives on the implementer's lane branch, built from the spec alone. You make the engine
run it and prove it matches the real game. This is step 9 of [the
round](../../../docs/behaviours/cleanroom/PROCESS.md#a-round). The clean crates are the
implementer's, and you
never edit one, not even a mechanical fix that another crate forced: report it to the root, who
makes mechanical fixes after the check and sends the rest to an implementer. When the model needs a
change, report it as a finding for the next round.

The game code you write is platform code
([PROCESS](../../../docs/behaviours/cleanroom/PROCESS.md#game-holds-the-platform)): the content
loader, the
loop runner over the clean schedule, the encoders and the outputs. Each rule of what the player
sees or hears, and when, comes from a model; where the wiring needs one that no model gives, you
return a typed Unsupported and report a finding that goes back to a clean round.

## Steps

1. **Read** the owning spec, [research notes](../../../docs/behaviours/research/README.md)
   and model interface. Record retained differences and their owners in the matching gap
   note. Send rule changes to the observer. Map every input to a production owner
   or an independently observed scoped input, and every output to its consumer or declared limit.
   A constant game would supply in place of a missing producer becomes an observed input of the
   scoped case, or a typed Unsupported.
2. **Wire production.** Use the clean schedule row to place the call in the module of
   `game::production` that runs that stretch of play. The engine holds the complete clean State.
   Adapters supply traits and publish complete outputs. Validate before committing State
   and outputs together. Write only wiring,
   which steps the model, passes its rows and content in, and hands its outputs to the encoders.
   Write it from the spec and the model's interface, and leave the code in `verify` and `import`
   where it is. Each order, wait, count, colour row, draw order, entry State or hand-on comes
   from a model's output or a schedule row. Where none gives it, return a typed Unsupported and
   report the gap to the root, naming the clean crate that should give it. Where the wiring would
   need a conversion between near-duplicate types, a second copy of state or an adapter around an
   interface that can't say what the model needs, report a finding for the shared type in
   [MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md) or the model output that removes
   it (MODEL
   §1 decision 38). Game gains no decision from a round (decision 43): add no `match` that
   converts one clean type into another. Done when
   `uv run --locked --project tools game-boundary origin/main` passes: it refuses a new module in
   game outside the platform and a decision added to a module outside it, and its error names the
   platform.
3. **Index witnesses.** Add short cases in `scenarios/replay/index.toml` and independent observation
   providers under `crates/verify/src/replay`. The common runner advances production from one seed;
   expected observations never become inputs or later seeds. State the rules, comparison fields,
   input provenance and unproved dependencies. Integrated claims require actual selected producers.
4. **Prove them.** Run each required case through its declared end, including the null control and
   available complete checkpoint continuations. Use role-authorised fault tooling to demonstrate
   the exact first failing cut and field. Run `uv run --locked --project tools run played` to check every reviewed run, or append `ROW` or ROW/START-END to select runs.
   One test process checks each run's held cuts and stop against
   `scenarios/replay/movie-progress.toml`. The command names runs that differ and exits with an
   error. When your work moves
   a run, change its `held` and `stop` there in your own commit (Jim, 2026-11-25): the replay
   suite, locally or in CI, holds every run to the file, and the root reviews the figures at
   landing. Record measured results for
   the reviewed baseline; approval of changed requirements is separate from generating them.
5. **Remove replaced execution.** Delete redundant owners, State copies, fallbacks and tests in
   the same change. Retain independently useful content, codecs and exact encoding by responsibility.
   Exact encoding is byte layout in the console's memory; an order, overflow or drop is behaviour,
   so report it as a finding for a round.
6. **Register and validate.** Update the report's model/provider mapping, then run the narrow checks
   ([lane](../lane/SKILL.md#prove-it)): the relevant part or checks, crate tests with `cargo
   test -p <crate>`, the affected replay cases, prereview against your base and each required
   witness whose code reads an item you changed, and the `game-boundary` and `mechanisms`
   suites. Run the played runs and the faults only when your change touches them. Report that
   head to the round gate. Take the gate's small findings in when you are resumed with them, run
   the narrow checks they touch, and hand the head over: the full proof, with the complete
   indexed replay baseline, the played runs and the full fault run, runs once at landing. When
   `movie-progress.toml` moves, check its figures in the dashboard (`codebase-report`). Done when the
   narrow checks and every affected case hold.
7. **Report.** Give the production interface, per-case outcomes and compared observations, null
   evidence, continuations, first divergences, fault proof, explicit coverage losses and missing
   dependencies, removed owners, `crates/game`'s net lines from `uv run --locked --project tools
   volume origin/main` with a reason for each added piece of wiring, game's decisions outside the
   platform before and after (the total `game-boundary` prints), each finding you sent back
   to a clean round, the runners' lines, exact head and turnaround.
