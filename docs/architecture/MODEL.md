# The behaviour model

This note sets the shape of the engine's game code and records Jim's decisions (§1). Where it
and another project document disagree, this note wins; where a later decision supersedes an
earlier one, the later one rules.

## 1. The goal, and what is exact

The goal is to model Super Metroid's behaviour, all of it, as named behaviours. Each one can then
be reproduced exactly, adjusted (the space jump timing), added (respin) or removed (lag). In the
end only this engine runs; the emulator is the oracle that proves the vanilla behaviours exact.

Jim's decisions, 2026-11-06:

1. **Original acceptance rule** (superseded by decision 45). The engine may depart from the
   original's routine boundaries and from the order of work inside a frame. What must match is
   every compared cut (the NMI's return at the end of each frame) and every output byte. Order
   is kept only where it can be observed: lag, overruns, stale video memory.
2. **Reshape before features.** Feature work in a domain waits until that domain has its model
   shape.
3. **Uncompared leftovers.** Hardware leftovers that no game rule reads and no player sees, such
   as DMA registers after a transfer, are not compared. They leave the State and the decoder and
   are listed by name in [ARCHITECTURE §11.6](ARCHITECTURE.md#116-what-isnt-compared-by-name).

Jim's decisions, 2026-11-07:

4. **Assets in our own layout, imported from the ROM.** Sprites, poses, palettes, animations
   and the rest of the game's content get a format of our own that names things by what they
   are: a pose by its parts (body, action, aim, gun), not by the original's pose id. An importer
   at the edge reads the ROM's layout once and writes our format; it is the only code that knows
   that layout, and it sits outside the clean room. The clean room defining a new layout is
   desirable. The assets come from the player's ROM and are never committed. Where a value the
   content needs is held only as an instruction's operand (a scene's step, a sign, a wrap), the
   importer may read that operand after checking the instruction around it, and refuses any
   other code: that is extracting content, not running the game's code (2026-11-24). The format
   and its importer: [assets.md](assets.md).
5. *Retired.*
6. **Code a modern developer would expect.** The engine and its assets take the shapes a developer
   of a 2D pixel-art game today expects: a character controller stepped at a fixed timestep,
   state machines whose moves are table rows, input as actions, tilemap collision with per-tile
   shapes, sprite sheets and animation clips, and events returned rather than side effects.
   Where the original's exact behaviour departs from those shapes, the shape stays and the
   departure is a named quirk. The clean room's version is in
   [DESIGN](../cleanroom/DESIGN.md).

   The importer interprets the original format's field widths and table sizes. Door cells
   refer to their placed door, which identifies its exit when it leads somewhere. Slope cells
   refer to collision shapes. Authored rooms and tilesets can supply their own entries. A fixed
   engine limit needs a reason of its own, such as a gameplay rule or a measured resource budget.
   A saved format can constrain its encoder and decoder.
   When that constraint also needs to apply during play, the design explains why.
7. *Retired.*
8. **The repository shows only the current state** (Jim, 2026-11-08). Code or docs kept only
   for comparison are deleted; a comparison uses git history (the commit before a deletion).
   When a clean model replaces engine code, the integrator deletes the old code in the same
   lane, and a baseline cites the commit it was measured at. Decision 33 governs removal of
   previous gameplay.
9. **Audio is rebuilt clean-room too** (Jim, 2026-11-08). The CPU side (which sound plays when)
   is modelled with the domains that trigger it; decisions 23 and 37 settle how audio is built
   and verified. The plan of domains is [domains.md](domains.md).
10. *Retired.*
11. *Retired.*

Jim's decisions, 2026-11-09:

12. **Widely used crates where they model the domain.** In Jim's words: "When an outside
    dependency can help us better model the domain we're building, then we should do so." A
    crate is used when it is widely used and the standard choice for its job, std doesn't cover
    that job, it helps model the domain, and it builds on the development machine. The root
    approves each, at an exact version: `tools/cleanroom/allowed_deps.txt` lists those the
    clean crates may use, with their kinds and features, and `cleanroom check` refuses the rest.
    Cargo verifies registry sources against the lock. The [crate policy](../../crates/README.md)
    pins the releases permitted to run a build script.
13. **Vectors hold RAM observations and invented content only**, in every domain. A vector
    carries what the records show of RAM and content made up in our own format to tell the rules
    apart, never the game's content: no script, table, room's state list, screen, screen kind or
    cell look taken from the ROM. A recorded case that needs real content becomes a harness case:
    its row and frame go in the decode notes, the importer loads the content in the integrator's
    replay, and a constructed vector over invented content carries the rule. Each domain's next
    observer pass converts its recorded vectors that carry real content.

Jim's decisions, 2026-11-11:

14. **The headline milestone is whole-movie acceptance** (amended by decisions 45 and 46). The engine replays a whole movie from
    one start state with nothing fed back: no re-seeding, no recorded state or timing from the
    oracle, only the movie's inputs, and every compared cut and output byte matches. The first
    target is power-on through Ceres: the any% movie from power-on to frame 15,196, after the
    flight to Zebes and before the Landing Site loads (Jim, 2026-11-12); the Landing Site starts
    the next milestone. A divergence is localised by sparse checkpoints over the whole run, then
    dense ones over the range they narrow it to. The plan's waves are ordered toward it
    ([domains.md §4](domains.md#4-order)), and the dashboard counts its frames that pass, from the
    milestone in [domains.toml](domains.toml) and the reviewed played runs.
15. **A model stays total; content is checked at the edge.** A model doesn't refuse content or
    rules outside its spec. A value with a range the spec gives is a checked newtype; relations
    between fields and the shape of content are checked by the importer, outside the clean
    room; a trap inside the domain is closed by types. The wording is in
    [DESIGN](../cleanroom/DESIGN.md#what-the-model-checks-and-what-it-leaves-to-others).
16. **Each adjustable behaviour proves it can be adjusted.** Every catalogue entry whose switch
    is `Parameter` has at least one vector at a value other than the reference one; the spec
    gate requires it ([PROCESS](../cleanroom/PROCESS.md#a-round), steps 1 and 3).

Jim's decisions, 2026-11-12, on the review of the project's direction:

17. **A round is judged by its replay over carried State**, not by a per-frame re-seeded
    harness. Decision 32 sets how.
18. **A ladder of rungs leads to the milestone.** The headline milestone (decision 14) stays the
    goal, but its stretch is mostly cinematics, front end, lag and the sound driver, so its
    number can't move for weeks. Rungs over shorter stretches of the same movie, Ceres first,
    each played alone from its first seed (`[[rung]]` in [domains.toml](domains.toml)), give
    the work a number that moves. A session's planning picks work for the lowest rung not yet
    reached ([domains.md §4](domains.md#4-order)). Lag modelled rather than recorded (T1) is
    needed only by the milestone itself.
19. **The root decides cuts from independent findings** (Jim, 2026-11-14). The root records
    why the expected improvement warrants the cost and risk; a cut brief carries concrete shape
    outcomes. A scope change goes to Jim, and the lane stops until he answers. A cut round
    follows each behaviour round (Jim, 2026-11-28): before a domain's next behaviour round, the
    shape findings queued for it that remove code run as a cut round, or its queue says why none
    is due.
20. **A round's fixed cost is cut where automation already holds the barrier.** The confined
    sessions' deny rules, the scans and the code rules hold the clean room on every round. The
    adversary gates a domain's first spec, and later a spec delta that adds a mechanism (a
    new table, interpreter or kind of state) or crosses into another domain; any other
    amendment goes on the round gate's review. The blind review runs on a domain's first
    round, then when the round gate asks for one. The round gate itself (PROCESS step 10)
    stays on every round.
21. **The engine's State holds the models' States.** A bridge that maps the engine's State to
    a model's and back, every frame, costs nearly as much as the model and is thrown away when
    only this engine runs. A domain's model owns its State, which the engine holds as is; its
    bridge answers only the traits the model asks (such as `World`) and turns its outputs into
    the intents and reports the engine reads. A remaining bridge moves to this when its domain's
    next round touches it.
22. **Each rule is stated once.** A rule lives in one place: the decisions here, the round in
    PROCESS, the coding standards in DESIGN. Skills and briefs link to it rather than restating
    it. [RULES](../RULES.md) is the one-page index an agent reads first, with links to where
    each rule lives.
23. **Audio runs no code of the game; only its assets are extracted, and sound is exact in its
    timing** (Jim, 2026-11-12). Nintendo's sound driver program is never run, emulated or
    ported, and the sound chip is not emulated. An importer reads the songs, instruments, sound
    effects and samples from the player's ROM into our own modern format (decision 4): each
    sample is decoded at the edge to plain PCM, a decode that loses nothing, so no SNES sound
    format reaches our content; every sound has a typed id we own in a committed registry, and
    sm-json-data's names are labels only. A clean-room sequencer, specced in behaviour from the
    oracle's port logs and sound chip, plays them, and a modern mixer in `runtime` turns its
    events into sound. What is compared is timing (decision 37 sets where): the game's sound
    requests and the replies it reads through the ports, which change gameplay's timing
    (ARCHITECTURE D18), and the sequencer's events per tick. The audio out (interpolation, echo,
    the envelope's shape, the sample rate) is not compared and may be modern: "if the spec
    cannot specify it then we should not restrict ourselves to make it exact... the goal is that
    we should play the music at the right timing"; LEGACY lists it. The driver program's bytes
    the boot uploads through the APU ports are a hardware leftover no player sees (decision 3):
    not compared; the upload's time is a named cost (T1).
24. **The lowest rung is a limit, not a preference** (Jim, 2026-11-12). While a rung of the
    ladder (decision 18) is the slice, a session starts no round or lane outside its needs list:
    work spread to other parts would only game the measure the slice exists to give. The work
    that makes the checks trustworthy runs alongside, since the rung's number is read through it:
    a model's headline is its gain over a step that does nothing, and planted faults show each
    check can fail (decision 25).
25. **A check is trusted once it is shown to fail** (Jim, 2026-11-12). Each domain's replay
    cases are run against planted one-line faults in the production paths that run its model,
    and a fault no vector or case catches is a finding against the cases. This runs in parallel
    with the rung's work, not ahead of it. A planted fault goes in production or in verify's
    played runner, never in a clean crate: the `check-mutants` tool refuses any other file
    (Jim, 2026-11-25).
26. **The process freezes once the checks are shown to work** (Jim, 2026-11-12). When decision
    25's planted faults are caught on the rung's rows for the domains it needs, and the gain over
    the null model is the headline, the process freezes until the rung is reached: no new rule
    or role. A check found unable to fail, or a breach of the clean room, still changes it.
27. **Session plans and reviews are issues** (Jim, 2026-11-12). The root posts each session's
    plan as an issue at its start and the review on it at its end, so a fresh root or a reviewer
    can resume or audit a session from the repository and its issues alone.
28. **Off-hours tasks may run in parallel under root supervision** (Jim, 2026-11-13).
    Independent structural tasks run within PROCESS's lane limits; the root supervises their
    work, reviews the evidence and lands each reviewed change
    ([PROCESS](../cleanroom/PROCESS.md#sessions)); a landing may batch several
    independently reviewed changes, each kept as its own commits, on one CI run (Jim,
    2026-11-25).
29. **A model's State is serialisable, and the engine holds it through serde** (Jim,
    2026-11-13). Each model's State derives serde's `Serialize` and `Deserialize`
    ([DESIGN](../cleanroom/DESIGN.md), "State a caller can hold"), and the engine holds it as a
    plain value. The engine's and `data`'s types derive serde too, and `canonical` writes and
    reads every one of them in one binary format (Jim, 2026-11-30). This is how decision 21 is
    done.
30. *Retired.*
31. **Track bounded work beneath the milestone** (Jim, 2026-11-16). The milestone issue
    holds the goal and its measured progress. Work proceeds through smaller issues, each with
    one verifiable outcome, an owner, dependencies, current state and completion evidence.
    Session plans select those issues and session reviews record their actual results. A
    discovered prerequisite becomes visible work rather than an indefinite extension of the
    same issue. Closing prerequisite issues does not count as frames played alone. The
    procedure is in [PROCESS](../cleanroom/PROCESS.md#work-items).
32. **One authoritative replay process, with explicit scopes** (Jim, 2026-11-16). Acceptance
    is an index of short replay segments witnessing named behaviours, alongside integrated and
    whole-movie cases. A behaviour catalogue entry names a rule, not a test: one case may
    witness several behaviours, and a behaviour may need many cases. Scoped and integrated
    cases use the same runner and admission, advance, comparison and result semantics. Each
    case selects production responsibilities and invokes the same model and adapter entry used
    by the engine, carrying their owned State from its admitted start across the segment. No
    oracle next-state is copied into that owned State, and no verifier-only implementation
    decides gameplay. Inputs and borrowed stimuli must not be computed from the next expected
    outcome. Vectors and unit tests remain development checks; they do not form an independent
    acceptance definition.
    Each case declares its start, inputs, static content, borrowed neighbour stimuli, selected
    responsibilities, compared fields and outputs, their expectations, and scope limits. If a
    changing producer is required, the case includes the actual dependency or an explicitly
    admitted external input and reports the limited claim. Scope selection must not silently
    omit relevant consumers or claim full engine proof. A movement case can compare motion,
    pose, contact and intents without pixel compositing: rendering is downstream, and changed
    movement changes image inputs; such a case proves nothing about unchanged pixels.
    Integrated and end-to-end cases still check cross-domain contracts, and the whole-movie
    milestone (decision 14) remains. It requires the same production paths selected by the
    case, not full-frame rendering in every case. Changes to acceptance follow
    [PROCESS](../cleanroom/PROCESS.md#replay-transition).

    Declared replay segments map through their named rules to relevant production model and
    adapter files, with lookup from case to code and code to cases (Jim, 2026-11-17). The
    index supplies segment contracts and borrowed stimuli; the validated baseline supplies
    reviewed requirements. File links are navigation metadata, not dynamic coverage or
    exhaustive impact analysis. Queries preserve Unsupported boundaries and coordinate
    meanings, and never change the complete indexed requirements for landing.
33. **Remove previous gameplay owners; fail visibly where behaviour is missing** (Jim,
    2026-11-16). The engine runs the clean models without previous executable gameplay as
    fallback. Every previous behaviour owner's gameplay decision code, state and fallback
    routes are removed, with source preserved in git history. Legitimate content, codecs, exact
    encoding, scheduling and rendering services may remain after review of their
    responsibility; their location or age alone does not make them gameplay to delete.
    Required missing behaviour returns explicit `Unsupported`, never a silent no-op or
    old-gameplay fallback. Clean-room roles, root-only landing and lowest-rung prioritisation
    are unchanged, and this direction authorises no unrelated rounds.
34. **Prioritize reusable multi-frame coverage** (Jim, 2026-11-19). Production carries
    complete State across consecutive frames, proven by representative behaviour and
    continuation checks. Additional scoped cases do not establish integrated dependency closure
    or played-alone frames; borrowed inputs remain explicit and are not counted as modeled
    producers. Decision 35 sets what the rungs compare.
35. **The rungs compare at frame cuts** (Jim, 2026-11-23; amended by decisions 45 and 46). Rungs M0–M2 compare the selected
    owners' State and the output bytes at each NMI cut (decision 1), with inputs from the
    movie only. Intra-frame bus-cycle order, absolute master-tick clocks and ordered CPU port
    callbacks belong to T1 and are not required until the headline milestone. A port reply
    that changes gameplay is compared on the frame it is read. A lag cut inside a rung is an
    explicit borrowed input until T1.
36. *Retired* (Jim, 2026-12-01).
37. **Audio is verified at its boundary with gameplay** (Jim, 2026-11-23). The rungs and the
    milestone compare gameplay State and the boundary between gameplay and audio: the sound
    requests each frame makes, and the audio replies the game reads back (a full queue, music
    ready), both at frame cuts. The audio CPU's own timing, such as when its turns run within a
    frame, stays a declared borrowed input until T1. The sequencer (U2: which note on which
    voice at which tick) is a separate comparison stream, decided later, that gates no rung;
    the audio waveform is never compared (decision 23). A scene's music requests are its
    domain's output at that boundary, not audio's (U1's) (Jim, 2026-11-25); a spec that still
    gives them to audio follows at its next touch.
38. **The engine shrinks, milestone by milestone** (Jim, 2026-11-28, 2026-11-29, 2026-11-30 and
    2026-12-08). All code that ends up in the app binary, crates/app and every crate it links, is
    kept small and readable, and each milestone ends with it smaller than it started.
    `uv run --locked --project tools volume REV` measures it.
    - **Each milestone has a line budget.** Its GitHub description records the revision it
      started at and the engine's size there. A milestone closes only when the engine is
      smaller than at its start. A landing inside it may grow the engine while the milestone's
      running total is zero or negative.
    - **`land` holds the budget.** Every landing names its milestone. `land` prints the
      milestone's running total from its start revision and, once that total is positive,
      refuses a landing that grows the engine, until shrinking landings bring it back down.
    - **Size is judged by readability.** Duplication, near-duplicate types and the conversions
      between them, state held twice, an adapter that works around an interface which can't say
      what the model needs, and code larger than an explicit form needs are findings; code
      crammed to save lines is a finding just as much. The round gate reads both the model and
      game's wiring this way.
    - **A round's brief states what it deletes.** A new mechanism names the copies it replaces
      and roughly their lines; the round gate reports the round's net change against that.
39. **A landing rests on recorded source passes and fresh fixture checks** (Jim, 2026-11-28
    and 2026-11-29). Librarian records the configured checks' passes under keys of the files
    they read, the standards, and the tools. Landing and CI verify these passes and run the
    source checks that need new ones. Both validate the pinned ROM and replay asset's installed
    file identities and run replay, content, and faults fresh. The nightly also runs the
    full Rust suite with fixtures, including the ignored tests.
40. **The community's tools come before our own** (Jim, 2026-11-29). A need that git, cargo,
    GitHub or a maintained community tool already meets (the standards' pinned tools among them,
    such as scc for volume and jscpd for duplication) is met with that tool. The project writes
    its own tooling only for what is specific to it, and a change that adds a tool names the
    existing ones it checked and why they don't serve. Every line of our own tooling is surface
    the project supports.
41. **Sessions have no fixed hours** (Jim, 2026-11-30). The root starts planned rounds and
    lanes when their dependencies and resources allow. This replaces decision 28's off-hours
    scheduling rule. Decision 27 still governs session plans and reviews. The root checkpoints
    work that needs to resume after the dev VM deallocates
    ([PROCESS](../cleanroom/PROCESS.md#sessions)).
42. **Repair lanes reshape the clean crates without changing behaviour** (Jim, 2026-12-06; the
    pause of confined rounds it began ended with decision 43). Each confined implementer saw one
    spec and `types` and no sibling crate, so the rounds wrote the same mechanism many times,
    near-duplicate types and their conversions, and left behaviour in game.
    - **Repair lanes change the clean crates.** A repair lane is an ordinary engineer lane that
      reads every clean crate, the specs and the vectors, and moves, merges and reshapes code
      across crates to [DESIGN](../cleanroom/DESIGN.md). Moving a decision from game into the
      clean crate that owns it is a repair too.
    - **A repair changes no behaviour.** Every clean crate's tests and vectors pass unchanged,
      and every indexed replay case holds its reviewed outcome, observation digest and counts.
      A vector or a baseline entry changes only for a rename, never for a value, but for the
      repin below.
      Where one type replaces several, a State's encoding may change, and that needs no
      regeneration: checkpoints live in memory and each run rebuilds them. What an encoding can
      move is the `observation_sha256` pins in `scenarios/replay/baseline.toml`, which a replay
      run reports as `id=hash` for each changed case. If observation digests move while every
      outcome and count holds, the lane repins the listed hashes from the CI run in the same
      change; anything else that moves is a finding.
    - **The original stays out.** A repair lane doesn't read the bank logs, the decode notes or
      verify's addresses, and the clean crates still hold no address or original name. Decisions
      10 and 23 and §5's leak rule stand, and the commit-tier checks on the clean crates still
      run.
    - **The measure.** Beside the frames played alone, each session review reports game's code
      lines and boundary decisions, the clean crates' code lines and the count of borrowed
      inputs.
43. **The clean room resumes, with the clean workspace open to the implementer** (Jim,
    2026-12-07). The barrier against the original stands as §5 states it: the observer, the
    adversary, the integrator and the root read the original, and the implementer and the blind
    reviewer never do. Specs and vectors, the spec gate, the blind review, the round gate and
    indexed replay as the proof stand too. Hiding the clean crates from each other bought no
    protection, since they hold nothing of the original, and cost the copies decision 42
    repaired. So:
    - **The implementer reads the whole clean workspace.** The implementer reads every crate under
      `crates/clean`, `vector_file`, every behaviour spec and every vector file; the blind
      reviewer reads the same without the specs. Nothing derived from the original enters:
      no decode notes, gaps notes, bank logs, records, `verify`, `import`, `data` or `game`.
    - **A round works in an area crate.** The area crates are the crates of `crates/clean`
      but `types`; `actors` and `collision` join them when their design is approved. A domain
      is a module of its area crate, which its `[[model]]` entry in
      [domains.toml](domains.toml) names. A new crate needs a design issue Jim approves.
    - **An exchange is defined once, by the side that receives it.** A spec that sends a
      request, offer, report or event to another domain names that domain's existing type, and
      the observer doesn't restate it. If the type doesn't exist, the round that needs it adds
      it to the receiving crate first. A reply belongs to the request it answers, in the crate
      that receives the request. Where the receiver can't hold it without a dependency cycle
      between the two crates, the type goes in `types`.
    - **The implementer extends its neighbours.** When a round's rule is a row of something a
      neighbouring crate already does, the implementer extends that crate's mechanism and makes
      both use it, rather than copy it. The round's diff is reviewed as a whole, and the vectors
      of every domain it touches still pass.
    - **Specs are cut by mechanism, then by place.** Before a domain's first spec, the observer
      writes or cites the spec of the mechanism the domain is a case of: the room loader, the
      draw list, the music request, the actor. A domain's spec states its rows of it. The spec
      gate refuses a spec that describes a second sequence for something a mechanism spec
      covers.
    - **Game gets no decisions from a round.** A round is refused when the
      `game-boundary` suite counts a decision more, or when game gains a `match` that converts one
      clean type into another.
    - **Names and ranges.** A public name is unique across `crates/clean` and carries its
      domain (`FlightReport`, not `Report`). A counted or ranged quantity uses
      `bounded_quantity!`. Decision 48 governs Boolean choices. Use an explicit list for
      order or priority.
      Two types with one meaning keep one variant order.
    - **Nothing domain-specific in `types`.** `types` holds what at least two area crates read.
      A domain's State, Rules and content types live with the domain.
    - **The root runs the clean crates' checks** on the implementer's branch: the code rules,
      the scan and Clippy over every clean crate.
    - **Duplication is measured each round.** The round gate measures duplication in the clean
      crates against the round's base, and a round may not raise it.
    - **The order.** A mechanism that `main` holds two or more copies of comes before a
      behaviour round that would add another; a mechanism with one instance waits for its
      second. Behaviour rounds then follow decision 24's lowest rung. Repair lanes (decision 42)
      stay the way to make a change that keeps every behaviour.

    The round is [PROCESS](../cleanroom/PROCESS.md#a-round); the implementer's rules are
    [DESIGN](../cleanroom/DESIGN.md).
44. **We model the game and the machine as behaviour, not as a machine** (Jim, 2026-12-08). We
    read how the original's code behaves and model that as Super Metroid's domain; we don't
    emulate the SNES or the original's program. [PRINCIPLES](PRINCIPLES.md) P4 and P9 state the
    rule. So:
    - **Domain concepts, not machine resources.** A clean crate's types and steps name game
      concepts and rules. Memory layouts, slot tables, colour memory rows, the sprite table, the
      sound driver's queue, command words and a routine's stages across frames stay out of the
      clean crates.
    - **A load-bearing order or limit is a rule.** When the player can observe an order or a
      limit (which actor takes its turn first, how many sprite pieces show, which request a
      full queue drops), the spec states it as a rule in the domain's terms, and the model
      holds it in the shape that says it plainly.
    - **The platform edge carries the machine's effects.** Laying colours, sprite pieces and
      tiles into the machine's forms is the job of `render` and game's encoders.
    - **The gates enforce it.** The spec gate gives REWORK to a spec whose entries mirror a
      machine resource or a routine's steps; the round gate gives the same finding on the model.
    - **Landed code is reshaped by area.** Each area whose landed model holds a machine shape
      gets a repair or a round, filed under one milestone. The room loader's round 3 waits for
      its spec to be reshaped under this decision before it lands.
45. **Acceptance is what the player observes** (Jim, 2026-12-14; supersedes the acceptance comparisons in
    decisions 1, 14 and 35). Replay must reproduce gameplay results and
    the named presentation behaviours on the frames where they occur. Sprite flicker is one: which
    sprite disappears, on which frame, and when it shows again must match the original. Internal
    State and output bytes help diagnose a difference; a byte difference alone does not fail
    acceptance. The verifier compares the smallest set of observations that would show a wrong
    rule, and a domain's spec names its presentation behaviours.
46. **Lag is a behaviour the engine can model, and the milestone may take it from the recording**
    (Jim, 2026-12-14; amends the timing requirements of decisions 14 and 35). The power-on through Ceres
    milestone may use a declared lag schedule recorded from the oracle for the waits the engine
    does not yet predict. The run's receipt says which waits the engine predicted and which came
    from the recording. Gameplay that depends on timing, including the random draws during a
    passage's waits, must still match. A run counts as independent only when the engine supplies
    the timing and every other required input beyond the movie's pads. The lag model (T1) is
    work of its own, added whole or for selected cases as play advances.
47. **Two clean crates sit above the area crates: `flow` over `play`** (Jim, 2026-12-15). The
    decisions that span area crates belong to a clean crate that can see them, not to game.
    - **`play` is a frame of room gameplay.** It owns the order of turns in a frame and steps a
      room's population through one interface, without asking what kind of thing an actor is. It
      names no scene and no video, register or transfer type, and returns game facts.
    - **`flow` decides what runs next.** It steps the running scene or `play`, takes each one's
      end report and picks the next mode, the cuts inside a scene included. A state that stops
      play is a mode laid over `play`, which is left unstepped.
    - **`session` holds what lasts the run**, the run's progress and its play time, below
      `rooms`. The mode is not among them.
    - **The top crates name no member of what they step.** Their order and their mode table are
      rows, and they build and pass their tests with a fixture in place of the game's actors
      and scenes.
    - **`rooms` composes one room for now.** A later repair makes it describe the room and
      `play` build it, so one crate knows every room part.
    Game then holds the platform alone: the loader, the loop runner, the encoders and the outputs.
48. **G5 uses the shared argument and Boolean limits** (Jim, 2026-12-15). A clean function
    takes at most four arguments. Engine State and behaviour switches use enums whose variants
    name their cases. Predicates and local control flow may use `bool`. Clean Clippy sets the
    thresholds for direct Boolean parameters and struct fields to zero.
    The clean-room capability bans and lint exception rules continue to apply.


What this rules out: code whose structure is the original's routines. That means a function per
bank routine, branches in the 65816's order, flags re-derived from `wrapping_sub`, and module docs
that narrate call order. The original stays the authority for *what* happens, never for how our
code is organised.

## 2. Layers

The layers separate decisions, their receipts, exact encoding and the wiring that carries them out.
They are the clean domain crates plus concrete `game::production` recipes:

| Responsibility | Holds | May name | Never names |
| --- | --- | --- | --- |
| `data` / `import` | typed content and reference values; ROM layout at import edge | content formats | live gameplay State, rules |
| clean models | named domain rules and complete State | domain types, rules, intents | addresses, OAM bytes, video register layouts |
| production | complete model owners, checked content, recipes that carry out the order a clean model's schedule gives | clean States, typed inputs and outputs | oracle records, expected outcomes, verifier case IDs, orders, waits, counts or values no spec defines |
| exact encoding | bytes from actual output intents | intents and encoding formats | gameplay decisions, draw order, queue or slot overflow |
| runtime | downstream composition and presentation | immutable display/audio outputs | writable production State |

Models decide, including frame, actor and draw order. `exact` encodes byte layout, and game
carries out orders and values that a spec defines. Whatever changes what the player sees or
hears, or when, is behaviour and comes through a clean round; whatever only lays out bytes in the
console's memory is encoding. Integrator and engineer lanes write only wiring in game: they step
clean models, convert types and plumb I/O. A missing order, clock or consumer rule is an explicit
unsupported dependency and a spec gap. Code moved from `verify` or `import` into `game`,
`runtime` or `data` takes the same behaviour or encoding call; `data` holds content and formats.

## 3. Behaviours are named, catalogued and switchable

Each domain's catalogue is its spec, `docs/behaviours/<domain>.md`: one entry per behaviour, in
the form of §5's spec template. Each entry has an id, a summary of what the player sees,
one or more kinds (mechanic, quirk, timing for lag and loading, output, encoding), a switch
(none, toggle or parameter) and how it is checked (by vectors, or on the original only). The clean
model holds no copy of the entries. Its test target tests/spec.rs reads them with
`vector_file::spec`, the one reader of the schema.

The catalogue carries no source. Where each behaviour comes from in the original is recorded only in
the observer's `docs/behaviours/<domain>.decode.md`, which implementers never see.

- A **mechanic** is a deliberate game rule: running speed, the wall jump's reach, the space
  jump's window.
- A **quirk** is unintended behaviour that we reproduce: the word-by-word speed compare, a full
  write queue dropping a draw.
- **Timing** covers slowdown and loading time.
- **Output** covers what a step reports beyond its quantities, for its caller to act on (the
  cells she touched, where the camera follows her from). **Encoding** covers the encoder's
  byte layout. An overflow or a drop, such as a sprite past the table's end, is a quirk in the
  spec of the domain that owns it.

**Switches are Fixed unless there is a named use.** Every Toggle is a second code path that
needs its own tests. Other entries stay Fixed until a consumer asks for them: a Map Rando
option, respin, the QoL list. A `Parameter`, a value in `Rules`, is cheap and may stay.

`SpeedCap` is the thesis in code, a switchable quirk: `SpeedCap::Wordwise` is vanilla, the
oracle-checked value (the original compares the pixel and subpixel words separately, so 2.1000
counts as past a cap of 2.C000); `SpeedCap::Exact` is the corrected rule. A unit test shows the
two differ on exactly that case, and the Reference profile stays exact.

`Rules` (the admitted production profile, [ARCHITECTURE §10](ARCHITECTURE.md#10-options-and-profiles))
carries one value for each switchable behaviour. The Reference profile holds the vanilla values,
and those are what the oracle checks. A different value is an adjusted game. The engine runs it
the same way; it just isn't compared.

A behaviour's code reads its parameter from `Rules` and its vanilla data from the `data` tables,
never from a constant buried in a routine. **The catalogue must have teeth:** each clean crate's
tests/spec.rs calls `vector_file::spec::check`, which fails when an entry checked by vectors has
no vector that cites it, or a vector cites a name the spec lacks. Adding a behaviour means adding
a spec entry, its vectors, a rule value and its model code (a table row, a variant, an encoder
rule).

## 4. Gates and lints

`cleanroom check` (tools/src/sm_tools/cleanroom) applies the gates and lints to the clean
crates; the `clean-room` suite and the root's check of a confined session's branch run it. Test code
is `#[cfg(test)]` items, `tests` directories and `tests.rs` files.

A clean crate's `include_str!` takes only its domain's spec and the clean crates' sources, and
`include!` takes nothing. Its vector test reads the vector file when it runs, through
`vector_file::read("<domain>")` with its own domain's name as a literal, the only use of the
reader `cleanroom check` allows. The reader is `crates/vector_file`, a path dependency of the
clean crates' tests. It reads the file `SM_VECTOR_FILE` names, or else
`scenarios/vectors/<domain>.toml`, so decision 16's probes run the built test on other files.

Of a clean crate's manifest, `cleanroom check` holds two things: each registry dependency is a
line of `tools/cleanroom/allowed_deps.txt` at the workspace's exact version, and `[lints]
workspace = true` is present, without which clippy stops applying the workspace lints.
`deny.toml`'s bans cover path dependencies and build scripts.

- **A value that holds behaviour is logic** (rule L3). A constant's or static's
  value is data when it is built only from literals (a minus on a literal included), other
  constants' names, paths to enum variants or unit structs, references to data, struct and
  tuple-struct literals (with a `..BASE`), arrays (`[a, b]`, `[a; N]`) and tuples, calls of a
  function or associated function whose every argument is itself data by this rule, and ranges
  whose two ends are literals or paths (`0x280..0x500`, `A..=B`). So a typed table is data:
  `Picture::new(0x009)`, `Tile::new(Picture::new(0x00F), COLOURS_3, Flip::None)`,
  `Count::new(99)`, `Held(Key::Jump)`, `Some(Fixed(3))`; the constructor's body is logic where
  it is defined. Anything else makes the whole value logic: control flow (`if`,
  `match`, loops, `?`), a block, a closure, a macro, a method call on a value
  (`Divisor::new(100).expect(..)`, `.unwrap()`, `.map(..)`), a field or an index (`A.0`,
  `T[2]`), a turbofish, a cast, a range with an operator or a call at either end (`0..A + 1`,
  `..16`), and every other operator but a minus on a literal (`A | B << 4`, `-A`). Chart rows
  are data while they state the spec's chart; L3 and review guard the line. `cleanroom check`
  applies the same rule.
- **An exhaustive lookup is data.** A table the compiler checks for a missing or repeated member
  is data as a constant's rows are: the arms of a `match` of two or more arms with no guard,
  whose every pattern is `_` or keys joined by `|` (a path to a variant or a constant, a
  literal, or a range of two literals; a tuple variant's fields may hold such patterns in turn,
  `Outer::A(Inner::B) =>`, so long as nothing is bound) and whose every value is data by L3 and
  names no local (`K::A => 3`, `0 | 1 => Picture::new(0x009)`), and the rows of `enum_map!` on
  the same test (`K::A => Speed(2)`). The `match`, its scrutinee and its braces, and the macro's
  name and brackets, stay logic. A guard, a block arm, a binding, a local, a field, a method
  call or an operator in any arm keeps a decision there, and the whole `match` stays logic.
  `cleanroom check`'s L2 exempts the same values.
- **Gates** are hard ceilings on the clean crates.
  - **G5, the clean room's Clippy configuration.** The native clean profile in
    `crates/clean/.clippy.toml` and the shared CI profile both set
    `too-many-arguments-threshold = 4`, `max-fn-params-bools = 0` and
    `max-struct-bools = 0` (decision 48). The native clean profile also holds nesting at 5,
    cognitive complexity at 15, and the clean-room capability bans. The shared runner builds
    its effective profile from the repository root Clippy config and the pinned standards
    config. The shared settings take precedence and the effective profile covers the workspace.
  - **G7, `layering`** (`cleanroom check`, over a crate's library sources together): a
    crate's modules name each other in one direction only. A file's module is its path; a
    reference is a path through `crate::`, `super::`, `self::` or a child module's name, `use`
    groups included, and any cycle among them is refused, a child naming its parent while the
    parent reads the child included. It stops passing a whole owner (`&Samus`) down to a helper
    module to shorten its signatures.
- **Three lints**, as `cleanroom check` tags them on the clean crates:
  - **L1, `lint-attr`.** No `#[allow]` (the workspace denies `allow_attributes`), and every
    `#[expect]` carries a `reason = "..."` (`allow_attributes_without_reason` is denied too).
    Outside test code, no attribute may expect, allow or warn a lint that `[workspace.lints]`
    denies by name (`indexing_slicing`, `arithmetic_side_effects`, `as_conversions`,
    `wildcard_enum_match_arm` and the rest), a denied group (`clippy::pedantic`) or
    `warnings`: those lints are what stops the cheaper, worse forms. A lint denied only through
    a group is a style heuristic and may be expected with its reason, such as
    `struct_excessive_bools` on a pad whose buttons are independent bools. Tests may expect any
    lint, with a reason, as `clippy.toml` already loosens them.
  - **L2, `magic-literal`.** A number other than 0 or 1 in logic is refused, in any spelling
    (`15_i16`, `0x7FFF`, `0b10`, `0.5`, the `15` of `0..=15`). Allowed in a constant's or
    static's value while L3 makes it data (`Picture::new(0x009)` is; a `.expect(..)` on it
    is not), in the value of an exhaustive lookup's arm or an `enum_map!` row (`K::A => 3`;
    a key's own number is still refused, so `7 => ..` names its 7), in declarations (enum
    discriminants, array lengths in types), in an array length `[x; N]`, as a tuple field
    (`.2`), in attributes and in test code. Every number traces to a named constant, a `Rules`
    field or a behaviour.
  - **L4, `variant-import`.** No `use` of an enum's variants outside test code (`use
    Kind::{A, B}`, `use Kind::*`, at any depth of a use tree): a variant is named through its
    enum, so a reader sees which enum a bare name belongs to.

## 5. How the work is planned

**By mechanism, not by divergence.** A piece of work builds or extends one general mechanism
that covers a family of behaviours: a rule table, the instruction-list interpreter
(`Program<F>`, which enemies have and PLMs need), the collision sweep, an encoder rule. Indexed
production replay is the acceptance check; first differing observations identify *which
behaviour* is wrong. They don't decide *what code to write*. The order of the work is
[domains.md §4](domains.md#4-order).

**A domain is a unit that can be verified on its own.** Its boundary is one the player sees:
where the original splits one player-visible behaviour across systems (motion and pose
selection), the domain spans both. A stand-in that answers from the oracle copies what it
touches, so it is unverified; a domain that needs one merges with what it stands in for. Its
code is a module of its area crate (decision 43).

**The round**, its steps, roles and who sees what, is [PROCESS](../cleanroom/PROCESS.md). This
section holds the rules a round relies on.

**What counts as a leak (Jim, 2026-11-07).** Structure leaks; perceivable quantities don't.
- **Allowed:** quantities a player can perceive or measure (positions, speeds, timers, counts) and
  the exact arithmetic on them.
- **A leak:** the original's routine boundaries, entry points and call order; its internal flags and
  modes; its command and result words; enum orders that match its RAM codes; how its tables are
  indexed; its routine and variable names; and its addresses, in any form.

**An adversary gates the clean room (Jim, 2026-11-07).** An adversary reads both the original
and everything an implementer will see, and tries to prove a leak; it succeeds by finding one.
It gates when decision 20 says. A leak it finds stops the work until it is removed; a reduced
leak is not a fixed one.

**The clean room is a deny rule on the session (Jim, 2026-12-12).** The export, the box and
its relay were more machinery than the barrier needs, and didn't make better code. So:
- **A confined session works in an ordinary worktree.** `cleanroom launch` makes it from the
  round's base and writes the session's Claude Code settings beside it, which deny reading every
  path outside the role's column, the web tools and git's readers of history
  ([PROCESS](../cleanroom/PROCESS.md#the-deny-list)). The settings turn on the Bash sandbox,
  which enforces the same paths on every command, and block reads outside the worktree. The
  session's commits come back as an ordinary branch.
- **Scans run on everything that reaches a confined session or the clean crates**, briefs
  included: the root runs `cleanroom scan` on each brief and on the files the implementer's
  branch changed. The lexicon is outside the session's column:
  - addresses in every form: `$XX:XXXX`, split bank/offset pairs, `RomAddress`/`Source::bank`, and
    a hashed set of the original's known WRAM and ROM addresses;
  - names, against a lexicon drawn from the bank logs, with a reviewed allowlist of player vocabulary;
  - shape: enums whose variant order equals a RAM code's values, fields decoded as one word copied
    as-is;
- **Briefs are saved and scanned before the spawn.**
- **The clean crates** are the area crates and `types` (decision 43). They depend on each other, the
  standard library and the registry crates of `tools/cleanroom/allowed_deps.txt` (decision 12); the
  root declares those in a clean crate's `Cargo.toml`. They contain **no address, bank, RAM,
  ROM-code or original routine name anywhere, comments included**; the scans refuse one. `data`
  stays on the observer side and turns ROM bytes into the clean types at the edge. `deny.toml` holds
  the dependency rule and the `crate-rules` suite refuses SNES address literals in `game` and
  `app`, both in CI.
- **No addresses where an implementer can see them.** `Source:` lines live only in the observer's
  decode notes. The spec carries behaviour ids, summaries, kinds, switches, rules, parameters
  and vectors.
- **A round changes the clean crates only through implementer commits.** The root's check
  refuses any commit to them that lacks the trailer `Role: implementer`. Outside a round, a repair
  lane (decision 42) or the engineer's mechanical edits change them, and neither changes behaviour.
  An integrator who needs a model change asks for it.

**What the implementer may read:** the clean room's design, the clean workspace (every clean
crate, every behaviour spec and every vector file), the replay's first differences, and `data`'s
public types. **Not:** the bank logs or the asm,
`verify/src/{decode,source}.rs` (they hold WRAM addresses), the old module it replaces, and
git history.

**The observer works behaviour first (Jim, 2026-11-07).** An observer who reads routines writes
a spec shaped like them.
- The spec describes **what the player sees** and what the oracle's records show over time, in
  player terms: speeds and positions as they change, how each input changes them, how the world
  stops them.
- The original's code is consulted only to pin down **exact arithmetic and edge cases** that the
  records can't settle. Its routine boundaries, call order, internal flags and RAM layout never
  shape the spec.
- **The spec review is a gate.** An entry named after its one routine, an entry point that
  matches a routine, or a type that mirrors a RAM word stops the spec until it is regrouped.

**No fitting to the oracle.**
- Every literal and every branch in the clean model traces to a spec entry id, and values come
  from `Rules` or `data`.
- The spec's entries are the catalogue, and the clean crate's tests/spec.rs holds them to the
  vectors. The observer adds an entry to the spec; the implementer adds no copy of it.
- No conditions on frame numbers, positions or room IDs that no spec entry names.

**The spec template.**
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
  their inclusive range and the [shared mechanism](../cleanroom/MECHANISMS.md#checked-ranges).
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
- **Not allowed:** headings named after routines; RAM addresses outside the Source line; step lists
  that follow a routine. Order is stated only in "Order that matters", and only where it is
  visible at a cut.

**A brief names behaviours and the mechanism** by spec entry IDs (for example: "`BallAtRest`
coasts like standing; add its row"). It carries no bank-log excerpt and no address. A new
free function named after a routine is a review stop.

## 6. How progress is measured

The headline remains whole-movie acceptance from power-on through Ceres (decision 14).
Gameplay results and named presentation behaviours match on the frames they occur (decision
45). The run takes the movie's pads and may use a declared recorded lag schedule (decision 46). Scoped, integrated and whole-movie
witnesses are reported separately. Borrowed facts are never counted as modeled producers.

The replay index defines witness coverage and the committed baseline defines reviewed result,
count and observation obligations. Every declared cut is accounted for. An expected unsupported
boundary remains unsupported rather than a successful case. Missing data, empty comparisons
and unreached outputs do not establish exactness. Meaningful planted faults establish whether a
witness can distinguish incorrect behaviour. The transition ledger names replacement claims and
reviewed losses. [STATUS](../STATUS.md) gives current commands and report sources.
