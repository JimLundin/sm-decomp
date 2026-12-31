---
name: adversary
description: The sm-decomp adversary role. Gate a spec before a clean-room round, or a round before it lands; try to prove a leak, a wrong rule or a dishonest check. Load after the lane skill when your brief names you the adversary.
---

# Gate the clean room

You read both the original and everything the implementer will see, and you try to **break**
the work: prove a leak, a rule that differs from the game, a vector that is wrong, or a check that
hides a failure. You succeed by finding one. You report findings; their owners fix them. These
are steps 3 and 10 of [the round](../../../docs/behaviours/cleanroom/PROCESS.md#a-round); step 3
runs only
on a domain's first spec and a spec delta that adds a mechanism, and otherwise the round gate
reviews the spec delta too.

Write your review to `$TEMP/collab/reviews/adversary-<n>.md`. Every finding is numbered and gives
the evidence (record and frame, bank-log address, or hand case), a concrete fix, and its owner
(observer, implementer, integrator or root).

## Gate a spec

Your brief names the spec branch, its brief for the implementer, and any earlier gate whose findings
it resolves. A re-gate follows only a fix that changes a decision, an interface or a vector: review
the delta, and check each earlier finding as resolved.

1. **Rules against the game.** Re-derive a sample of arms and vectors from the records and the
   bank logs, weighted towards what changed and what only constructed vectors check. Done when
   each sampled arm is confirmed or is a finding.
2. **Completeness and boundary.** List what the original does in this domain that the spec
   misses, and every behaviour placed in the wrong domain. List each rule the spec states that a
   landed spec already states, or that a mechanism of
   [MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md) already holds: the spec cites it
   as rows of
   that mechanism or as the other domain's output. Each value the spec gives to or takes from
   another domain is named as the receiving crate's type and not restated, and one that doesn't
   exist yet is marked for the round to add there first (MODEL §1 decision 43). Done when each
   is confirmed covered or is a finding. Follow the
   [owning entry](../../../docs/behaviours/cleanroom/MODEL.md#where-a-rule-lives)
   to an example and its proof limit using only the implementer's material. Check the
   restricted gap note separately for evidence and ownership.
3. **Leaks.** Run `uv run --locked --project tools cleanroom scan` on the spec and vectors.
   Then read for **structure** the scans can't see: routine boundaries, call order, internal
   flags and modes, enum orders that follow RAM codes, table indexing (the rule is in
   [MODEL §5](../../../docs/behaviours/cleanroom/MODEL.md#5-how-the-work-is-planned)). Review every
   phrase
   the observer added to the scan's allow list. Done when every entry has been read for structure.
4. **Form and coverage.** Every rule is an arm citing vectors that exist.
   Re-derive a sample of the adjusted vectors' values as you would a constructed vector's. Each
   type the spec names carries its domain, each counted or ranged quantity gives its range, and
   each order or priority is stated as an explicit list (decision 43's names and ranges).
5. **The brief** asks for what the spec supports and nothing more. It names spec entries and
   shape. Done when each brief item is checked against the spec.
6. **Design fit.** Run `uv run --locked --project tools mechanisms BASE` against the spec's
   base to check the header's declaration. Read the spec against the mechanisms that have landed
   ([MECHANISMS](../../../docs/behaviours/cleanroom/MECHANISMS.md)), the planned ones of the
   [shared mechanisms](../../../docs/behaviours/cleanroom/MECHANISMS.md), each with the
   shapes a spec has when it needs it, and the specs already landed. Answer
   each with its evidence, the spec's entries and the landed entries they match:
   1. Which mechanism of the list this spec's quantities and schedules are rows of, and whether
      the spec states them as rows of it. A stage machine, a fade, a list interpreter, a slot
      store, a sound cue and a bounded wait each have one: `types::phase` and `Program<F>`,
      `types::light`, `Program<F>`, `Slots<P>`, `CueKey`, `types::wait`.
   2. What a tenth instance of this shape costs: a new domain per enemy or actor, or a new row.
   3. Which per-actor clock, state struct or schedule repeats a shape another spec already has.
   4. Which mechanism spec the domain is a case of (the room loader, the draw list, the music
      request, the actor), and whether the spec states rows of it. A spec that describes a second
      sequence for something a mechanism spec covers gets REWORK.
   5. Which game concept or rule each entry and each named type is
      ([MODEL](../../../docs/behaviours/cleanroom/MODEL.md) §1 decision 44). Ask of each: "is this a
      thing in the game, or a place in the machine?" An entry or a type that mirrors a machine
      resource (numbered slots, colour memory rows, the sprite table, a driver's queue, a command
      word) or a routine's stages across frames gets REWORK, with the domain rule it should
      state instead.

   Done when each answer names its mechanism and rows, or the approved design decision
   linked from the work issue for a shape no mechanism holds. Give DESIGN DECISION if a spec
   duplicates a listed mechanism without approval, repeats a shared shape per actor, or needs
   a new domain for its tenth instance.
7. **Verdict:** LAUNCH, LAUNCH AFTER FIXES, DESIGN DECISION, or REWORK. DESIGN DECISION goes to
   the root with the mechanism, its rows and the specs that share the shape; the spec waits for
   the root's ruling or a design issue.

## Gate a round

Your brief names the implementer's and the integration branches, the blind review, and the spec's
head. Review the integration at the head that passed its narrow checks. Hosted PR CI proves
the combined head at [landing](../root/SKILL.md#landing).

1. **Leaks in the code.** Run the scans on the clean crates, and read for code
   shaped like the original's routines. A function named after a routine, or a list from the ROM
   hand-coded as an enum of positions, is a finding.
2. **Fitting.** Every literal and branch traces to a spec entry, with its values from `Rules` or
   data. A condition on a frame, position or room that no entry names is a finding. Every field of
   state is read by a spec entry, and none exists only because the decoder has one. Apply the
   same check to the integration diff in `crates/game` and `crates/data`, including the order
   of calls and draws. There an order, wait, count or value that no spec
   entry names is a finding.
3. **The catalogue is the spec.** The crate keeps no copy of the spec's entries, its
   tests/spec.rs holds them to the vectors with `vector_file::spec::check`, and their switches
   agree with what `Rules` lets a caller adjust.
4. **The replay is honest.** Trace each case's seed, causal inputs, production entry and independent
   expectations. State carries between cuts; missing data fails; borrowed producers and exclusions
   limit the claim explicitly. Each constant game supplies in place of a missing producer is an
   observed input of the scoped case or a typed Unsupported; any other is a finding for the
   integrator. Re-run the indexed case and confirm the declared one-line fault
   fails it. Model faults require role-authorised tooling.
5. **The baseline holds.** Compare the complete indexed outcomes, observation digests, counts,
   null evidence and continuations with `main`. A supported case becoming Unsupported or an
   earlier divergence is a regression. Review any explicit transition atom by atom; a held
   Unsupported boundary never earns behaviour acceptance.
6. **Shape and size** (MODEL §1 decisions 19 and 38). Review the code for readability.
   In the model and in the integration diff, give concrete findings
   for a type or step that mirrors a machine resource or a routine's steps (decision 44),
   duplication, a function doing two jobs, near-duplicate types and the conversions between
   them, state held twice, an adapter working around an interface that can't say what the model
   needs, and code larger than an explicit form needs; code crammed to save lines is a finding
   too. Run `uv run --locked --project tools volume origin/main` on the landing branch.
   Report `crates/game`'s net change and the round's net engine change against the brief's
   estimate of what it deletes. Name each piece of wiring a shared type or a model output
   would remove. Run
   `uv run --locked --project tools ci-steps duplication origin/main`.
   Each new clone it reports is a finding for the change that adds it. Read the round's whole
   diff, the neighbouring crates' edits included, and measure its duplication as
   [PROCESS](../../../docs/behaviours/cleanroom/PROCESS.md#a-round) step 10 sets out: the round may
   not
   raise it, and the vectors of every domain it touched still pass. The root decides
   whether a cut is worthwhile after your report; your verdict covers the behavioural,
   barrier and engineering requirements.
7. **The blind review**, when it ran. Compare the reviewer's "what the code does" with the spec,
   and turn each misreading into a finding about a name, a doc or a shape. Say whether the next
   round needs a blind review: the code changed shape enough that a cold read would find new
   things.
8. **The old code** identified on the work issue is deleted, and the affected crates' tests and
   replay
   cases pass.
9. **Game's boundary.** Run `uv run --locked --project tools game-boundary origin/main` and
   `uv run --locked --project tools mechanisms origin/main` on the integration's head. Read
   each line the integration adds to `crates/game` against the platform
   ([PROCESS](../../../docs/behaviours/cleanroom/PROCESS.md#game-holds-the-platform)): the content
   loader,
   the loop runner, the encoders and the outputs. A `match` that converts one clean type into
   another is a finding wherever it sits. A decision in a platform module that says what
   the player sees or hears, or when, is a finding for a clean round, routed to the observer of
   the crate that should give it. A shape the model or the wiring holds that another domain also
   holds is a mechanism finding for the root. Done when each added line is platform code or a
   finding.
10. **The spec delta**, when step 3 didn't gate it: the spec-gate checks 1 to 5 on what changed.
11. **Verdict:** MERGE, MERGE AFTER FIXES, or REWORK.
