# Clean-room model contract

This contract records Jim's decisions for building and accepting a model. A later decision
supersedes an earlier one where they conflict. Decision numbers remain stable for the specs.

## 1. The goal, and what is exact

Build a hardware-independent engine. By default it must reproduce each named behaviour of
Super Metroid exactly, including quirks caused by the original hardware. The original game
running in the emulator is the reference. The player can explicitly adjust, add or remove
behaviours.

- **1** Compare at frame cuts. Decision 45 defines acceptance.
- **2** Establish a domain's model shape before extending its features.
- **3** Drop hardware residue from state and decoding when nothing reads or displays it.
- **4** Import assets from the player's ROM at the edge into the engine's own types and layout.
- **6** Express player-visible limits in game terms. Each fixed limit needs its own reason.
- **8** Delete superseded code. Record retained observable differences with their integration gaps.
- **9** Rebuild audio behaviour in the clean room. See decisions 23 and 37.
- **12** Use a maintained crate where its model fits the domain.
- **13** Vectors may contain RAM observations and invented content. Cases that require real assets
    use the private replay fixtures.
- **14** The first milestone is continuous power-on through Ceres. Decisions 45 and 46 govern it.
- **15** Models are total over their declared inputs. The importer validates content and
    cross-field constraints. Checked types enforce quantity ranges.
- **16** Each Parameter entry needs a vector at a setting different from the reference.
- **17** Judge each round by replay over carried production state.
- **18** Plan against the lowest unmet [rung](../../architecture/domains.toml).
- **19** The root decides cuts from independent findings.
- **20** Gate a first spec or a new mechanism. Run the session restrictions and scans every round.
    Use blind review on the first round and when requested.
- **21** Game carries each model's state directly. Bridges answer the model's traits.
- **22** State each rule once. Refer to its owner from neighbouring specs.
- **23** Extract assets only. Rebuild the sound driver and its behaviour from observations.
    Compare the timing of audio events at the declared boundary.
- **24** Start only work the lowest unmet rung needs. Report production gain over a held-state step.
- **25** A planted fault in production, exact encoding, content or the played verifier must make the
    relevant witness fail. Keep the clean crates out of fault injection.
- **26** Freeze the process once its checks have demonstrated they catch their intended faults.
- **27** Keep each session's plan and review on its issue.
- **28** Decision 41 governs scheduling.
- **29** Each model exposes serializable state for the engine to carry, checkpoint and restore.
- **31** Track each bounded outcome, owner, dependencies, status and proof on a work issue.
- **32** Each indexed case declares its seed, inputs, content, borrowed stimuli, responsibilities,
    observations and limits. It steps the same production entry as the engine. Never copy the
    next expected outcome into state or derive an input from it. Several cases can witness a
    rule and one case can witness several rules.
- **33** Remove the previous gameplay owner and its fallback. Missing required inputs or
    capabilities produce a typed Unsupported boundary. Every reviewed case must hold its
    outcome, observation digest and counts.
- **34** Prefer reusable, multi-frame witnesses that carry production state, including restoration.
- **35** Compare gameplay and named presentation at NMI cuts. Declare timing borrowed from the
    recording. T1 owns intra-frame bus ordering.
- **37** Compare scenes' outgoing sound requests and the replies gameplay reads at frame cuts.
    Borrow audio CPU timing until T1 supplies it. The sequencer is a separate stream.
- **38** Review the app and everything it links for duplicate decisions, state, adapters and types.
    A mechanism brief names the copies it replaces. Report the net change with `volume REV`.
- **39** Test changed behaviour and affected callers locally. Hosted PR CI supplies the full
    landing proof once for the combined head. It verifies matching source passes, runs missing
    checks and freshly checks guards, baseline, witnesses, content and faults. Fast-forward
    `main` only to the reviewed head that passed CI. Nightly CI checks all reviewed played
    runs and the full Rust suite.
- **40** Check existing maintained tools before introducing one.
- **41** Sessions follow dependencies and resources. Checkpoint active work before VM deallocation.
- **42** A repair lane can reshape clean crates while preserving their behaviour, vectors and
    replay results. [Repair procedure](PROCESS.md#repair-lanes)
- **43** A domain belongs to a module of its area crate. Reuse a shared mechanism before specifying
    a domain's rows. The receiver owns its input type. Put a type in `types` when two area
    crates need it. Confined implementers read the clean workspace, specs and vectors.
    [Visibility and ownership](PROCESS.md#who-sees-what)
- **44** Express the game and machine as observable behaviour. Preserve quantities, timing and
    order a consumer can distinguish. Keep the original program's structure outside the model.
    The Zebes flight and Landing Site scenes describe the visible picture. The encoder in
    `game::exact` maps each description to hardware register settings.
- **45** Gameplay results and named presentation behaviours must match on the frames they occur.
    Byte differences diagnose a discrepancy. The selected behaviour determines acceptance.
- **46** Power-on through Ceres may take the movie's pads and a declared lag schedule. Report which
    waits the engine predicts. Independent replay supplies everything beyond the movie pads.
- **47** `play` owns the ordered frame of room gameplay and steps populations through one
    interface. `flow` owns mode selection, scheduling play or scenes, and handoffs. A mode
    that stops play leaves its state unstepped. `session` owns persistent progress and time.
    Keep both top crates independent of particular actors and scenes. Game owns the platform.
- **48** Use the shared argument and Boolean limits in the native clean Clippy profile.
- **49** Establish data relationships on admission and retain them in the types of state,
    reports and test cases. Preserve independent observations.
    [Construction and ownership](DESIGN.md#construction-and-ownership)
- **50** Give each observable hardware effect one owner in game terms. The simulation must
    run without SNES data layouts, an emulator or any particular host device. Given the same
    state, content, rules, inputs and timing, it must produce the same next state and timed
    events with or without graphics, audio and save output.

## 2. Layers

A clean model decides what happens, to whom and when, including draw order. Game supplies
content, carries state and wires requests. Exact encoding lays out the bytes. The verifier
selects and compares observations from those same production paths.

The model owns what becomes visible or audible and when. If a later step reads a prepared
picture, a sound reply or a resource limit, the model carries the fact that step needs.
Importers and save codecs translate between external formats and the engine's own types.
Renderers, mixers and exact encoders consume the model's decisions. No model reads back
encoded output or relies on device speed to decide its next step.
The [draft migration plan](hardware-independence.plan.md) describes how to reach this boundary
while preserving the evidence in §6.

Production admits one world and a selection of its systems. The selected frame
takes borrowed inputs and commits its resulting world after the selected steps
succeed. Checkpoints carry that world and selection with the identities of the
admitted content and rules.

The approved dependency order places `game` above `flow`. The `flow` crate calls
`scenes` for scene work and `play` for room gameplay. The `play` crate steps rooms
and their populations. Persistent progress and play time live below these crates in
`session`. [Design decision and implementation issues](https://github.com/JimLundin/sm-decomp/issues/1513)

## 3. Behaviours are named, catalogued and switchable

The domain spec is the catalogue. Each entry has a stable ID, kind, summary, rule, parameters,
switch and checking method. A switch starts fixed. A Parameter needs an actual use and an
adjusted vector. A Toggle selects a named alternative. The shared reader checks the catalogue
against its vectors.

## 4. Gates and lints

Use the [clean design rules](DESIGN.md), workspace lints and clean Clippy profile. G5 governs
complexity, nesting, arguments and Boolean limits. G7 refuses cycles between library modules.
L1 checks lint attributes, L2 checks numeric literals in logic, and L4 checks variant imports.
Clean-room checks distinguish declarative data from decisions in executable code.

## 5. How the work is planned

Follow the [round](PROCESS.md#a-round) and the [visibility rules](PROCESS.md#who-sees-what).
The observer records what a player or neighbouring domain can distinguish, including timing,
position and order. Keep original addresses, codes, routines and memory layout in the
observer's decode notes. Specify each model by mechanism. The implementer chooses its code
structure from the spec.

### Where a rule lives

Use the [behaviour index](../README.md) and the [domain plan](../../architecture/domains.toml)
to find the owner. A spec lives at `docs/behaviours/<area>/<model>.md`. Keep its
file stem unique across areas. It names the vector file and the first half of
`<model>/<EntryId>`. A shared rule has one owner. Other specs link to its heading
and give only their inputs, timing, outputs and examples. Keep existing IDs when
a consumer delegates a decision to a shared rule. If an exchange type is still
missing, mark it in the header until the receiving crate supplies it. Remove
the temporary marker when that change lands.

Link to the vectors that check the rule. Describe the remaining unproved cases
in terms a player or caller can observe. A reader must be able to apply the rule
with the implementer's material alone. Put source attribution, measurements and
comparison details in [research](../research/README.md) under the same area and stem.
Keep each retained difference, its evidence and remaining owner in the matching
gap notes. Link from research to the rule. Keep work assignments, replaced
code, dates, approvals and decision history on the work issue or decision record.

### The spec template

- **Header:** the domain's scope, what it reads from other domains and what it leaves to them,
  its notation, the mechanism spec it states rows of, and each type it gives to or takes from
  another domain, named in the crate that receives it (decision 43).
- **Rules are arms.** Each rule is one bullet of the form `<conditions> → <outcome> [vectors]`,
  citing vectors or recorded frames that exist. Exact formulas are in backticks. `checked` is
  its own bullet.
- **Each quantity:** its units, a domain type (an enum, never ROM codes), and **Read by**: the
  behaviour IDs that read it on a later frame, or "output" if it reaches bytes, or "none". "None"
  means it isn't State, so it is not decoded or compared (decision 3). A quantity that is State
  is one a caller can set to any value the spec allows and read back, so the engine can carry,
  save and restore it; the spec says so where the model's memory is listed. ROM codes belong in
  the decode notes. For a quantity with fixed bounds, give the reason for the bounds,
  their inclusive range and the [shared mechanism](MECHANISMS.md#checked-ranges).
  State what the rule does at a limit that affects play, with a case that reaches it. Give its
  saved width when the existing save format fixes it.
- **Each entry:** id, kind, summary, rule, params, switch, and **checked**. Its source in the
  original goes in the decode notes, never in the spec. The catalogue's bullets follow one schema,
  which `vector_file::spec` reads:

  ```text
  ### <EntryId>                    UpperCamelCase, unique in the spec
  - summary: <what the player sees>.        continued lines are indented two spaces
  - kind: <kind>[ and <kind>]...            each one of: mechanic, quirk, timing, output, encoding
  - switch: none | **Toggle**, <what> | **Parameter**, <what>
  - checked: oracle (...) | constructed (...) | original only (...)
  (other bullets: params, rules)
  ```

  A `### ` heading with no `- kind:` line is a section. Case, `**` and a closing full stop don't
  count. `oracle` and `constructed` mean vectors check the entry, which a vector must then cite
  in its `entries`; `original only` means only the original does.
- Keep routine names, addresses and routine step lists out of the spec. Describe order
  only where a cut can reveal it. Link to the schedule that owns the order.

**A brief names behaviours and the mechanism** by spec entry IDs (for example: "`BallAtRest`
coasts like standing; add its row"). It carries no bank-log excerpt and no address. A new
free function named after a routine is a review stop.

## 6. How progress is measured

Count consecutive matching cuts from power-on. Report seeded and scoped runs separately,
including borrowed inputs and expected Unsupported boundaries. The current
[index](../../../scenarios/replay/index.toml), [baseline](../../../scenarios/replay/baseline.toml)
and [played runs](../../../scenarios/replay/movie-progress.toml) hold the reviewed evidence.
