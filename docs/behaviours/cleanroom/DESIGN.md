# The design you build to

You build one domain of a Super Metroid engine: a model of what the game does, written from a
behaviour spec, as a module of the area crate your brief names. Your workspace holds every clean
crate, every spec and every vector file, and you may change any clean crate the round needs. This
note is the part of the project's design that applies to you. Everything you need is in this
repository; read nothing outside it.

## What you are building

- **A model of the game's behaviour,** in its own terms. The spec says what the player sees and
  the exact arithmetic behind it. You decide how the code is organised: the types, the functions,
  the tables. Shape it by the behaviour, not by any guess about how another program might do it.
- **Exact.** The spec's numbers and rules are exact, quirks included, and the vectors check them.
  The finished model is later checked against the real game, frame by frame.
- **Small and data-driven.** One kind of movement or situation is one row of a table, where it can
  be. One rule lives in one place. A row states something the spec gives as a fact (a speed, a
  cell, a row of a chart); a decision the code would otherwise make, such as which branch to take,
  stays in the code, and a constant or a table holds values, not control flow, closures or calls.
- **Built from the shared mechanisms.** [MECHANISMS](MECHANISMS.md) lists the mechanisms the
  models share, each a module of `crates/clean/render` (what a frame shows: the screen's light,
  colours and colour effects, the plane, sprite pieces and the sprite budget) or of
  `crates/clean/types` (the rest). Where the spec states rows of one, the model passes those rows to
  it and holds no copy of what it holds. Where the model needs a shape a listed mechanism has, it
  uses that mechanism as far as it goes, and the report names what it couldn't say.
- **A table keyed by an enum** names each member once, in one of three forms: an exhaustive
  `match` from each variant (or a constant, or a literal) to its value, with no guard and no
  block arm; `enum_map!` rows; or a constant's rows, each naming its member, gathered with
  `types::by_member`. The compiler checks the first two for a missing or repeated
  member; the third needs a test that checks the set. Its values are values: literals,
  constants, variants and constructors given only values, never a local, a field or a
  computation. Choose the form that reads best where the table is used. A set of her poses is a
  `player::pose::PoseSet`.
- **Shaped by types.** Define as many types as the behaviour needs. Values that travel together
  through several functions are a concept with a name. A flat `match`, a helper and an early
  return read better than decisions nested inside each other. A state is an enum, not a flag.
- **State a caller can hold.** Everything the spec lists as what the model remembers from one
  frame to the next is state another part of the game carries between frames, saves and restores,
  and sets when play starts part-way. So a caller can build each part of the state at any value
  the spec allows, and read each part back. The State derives serde's `Serialize` and
  `Deserialize` (a normal dependency), so the game can save it as it is: every field is
  written, in order, so no `skip`, `flatten`, `untagged` or `default` on it, no custom serde
  code, and a table by enum is an `EnumMap` with enum-map's `serde` feature on.
- **Concise.** Write the smallest clear code that models the spec. Each rule is stated once.
  Where two things run the same steps, write the steps once and let each supply only what
  differs, within your model and across the engine: a shape another model already has is in
  MECHANISMS. Every type, function and module carries a rule or a concept of the spec; a value is
  read where it lives, rather than copied forward or handed back by an accessor that adds
  nothing.

## One engine, written once

Every clean crate is part of one engine, and a reader moves between them. Read the neighbours
before adding a type: `types`, and each crate that gives a value to yours or takes one from it.

- **Your domain is a module of its area crate.** The area crates are the crates of
  `crates/clean` but `types`. Add no crate.
- **Mechanism first.** The rows your spec states go to the mechanism its header names: a
  module of `types` or `render`, or a neighbour's mechanism its mechanism spec names. Express a
  rule as rows of an existing mechanism before you write new code for it, and never write a
  second sequence for something a mechanism holds.
- **Extend a neighbour rather than copy it.** When your rule is a row of something another
  crate already does, extend that crate's mechanism so it says what you need, and make both
  use it. Every domain whose crate you change keeps its vectors passing; your report names each
  crate you changed and why.
- **A concept has one type in `crates/clean`.** A point, a fixed-point position, a direction, a
  box, a parity, a slot, a palette, a level of light, her supplies: use the one that exists. A
  type with the same fields as another, or a conversion between two types that say one thing,
  is a finding wherever it sits, game's wiring included.
- **A value two crates exchange is defined once, by the crate that receives it.** A request, an
  offer, a report or an event that one crate gives and another takes is the receiving crate's
  type, and the giver uses it; a reply is defined with the request it answers, in the crate that
  receives the request. The spec names it by its path. Where it doesn't exist yet, add it to
  the receiving crate before you use it. Where the receiver can't hold it without the two
  crates depending on each other, it goes in `types`. Neither end restates it.
- **`types` holds only what two area crates read.** A mechanism or a word of the shared
  vocabulary goes there. One domain's State, its Rules and its content rows stay in its own
  crate, however many of the game's crates read them.
- **A counted or ranged quantity is declared with `bounded_quantity!`.** No range-checked
  newtype has a hand-written `new`, getter, `TryFrom` or step. A count of frames left is one
  kind of quantity with one name for its step down.
- **A timed sequence is rows.** Steps that each show something for a count of frames are rows
  of `types::program` or of one clip type, read by one cursor. A sequence is never an enum with
  a variant per step and a `next` that matches them in order.
- **A crate has one State, one frame entry and one report.** A caller steps the crate once a
  frame. Parts that must run in an order run in that order inside the crate, never through
  the caller. What a frame produced is a list of events, or a report whose fields are always
  meaningful, never a struct of options the caller must fold.
- **Name stored states and behaviour switches with enum variants.** Predicates, local
  conditions and closure answers may use `bool`.
- **A public name means one thing across `crates/clean`, and carries its domain.** Two crates
  don't each have a `Slowdown`, a `Palette` or a `MusicRequest` unless it is the same type, and
  a domain's report is a `FlightReport`, not a `Report`.
- **The owner decides priority.** For a small fixed choice, resolve simultaneous
  inputs to a typed action with an exhaustive match. Keep an ordered table for
  a growing sequence. Changing an enum's declaration order must preserve the result.
- **A vector test reads the model's own types.** The harness deserialises a vector into the
  types the model exports and calls the crate's frame entry. It holds no enum that mirrors a
  model enum, no table of names to variants and no copy of a production table, and it makes no
  internal function public.

## What the model checks, and what it leaves to others

The model stays **total**: it doesn't refuse content or rules outside the spec, and every value
its types admit gives an answer. Checking is placed by what is checked:

- **A quantity with fixed bounds keeps its own type and uses the
  [shared range check](MECHANISMS.md#checked-ranges).** Construction and loading enforce the
  bounds. The domain decides what a step at a limit does. For example, a brightness level
  accepts 0 through 15. The fade rule keeps a full screen at 15 when it brightens.
- **Relations between fields and the shape of content are the importer's.** That a clip's marks
  fall inside its frames, or that a table has a row for each screen, is checked where the game's
  content is loaded into this format, outside this repository. The model doesn't check them
  again, and its docs don't say they are checked.
- **A trap inside the domain is closed by types.** A call the spec allows but that is easy to
  get wrong gets a type that rules it out: two arguments of one type that a caller could swap
  get a type each, or a struct whose fields name them; an `Option` or a sentinel value standing
  for something the domain doesn't have (`contains(None)`, a number set aside to mean "none")
  gives way to a type that holds only the domain's values.

## Load-bearing versus incidental

Build a hardware-independent model. Ask what a player or another part of the game can
distinguish, and on which frame. Keep that effect exact even when no device draws the
picture or plays the sound. The spec names the effect and its owner.

- **Load-bearing, kept exactly and stated:** a timer that wraps around, a borrow or carry
  between a value's whole and sub-unit parts (pixels and subpixels), and the order in which a
  frame's updates read each other's results. Each is a named behaviour where the spec names it,
  and the code says where it happens.
- **Incidental, replaced by the plain modern form:** storage widths (a quantity takes the type
  it needs; a width matters only where the spec says a value wraps or stops at it), code
  pointers and jump tables (an enum and a `match`), and hardware layouts (packed bits,
  interleaved tables, one table indexed by another's position).
- **Machine resources, replaced by the game's concepts:** a table of numbered slots, a row of
  colour memory, a sprite table, a queue with numbered places, a stage counter for a routine
  spread over frames. Model the room's actors, a door's colours, the pieces a frame shows and
  the music the game asks for, with the order or limit the spec states as a rule.

For example, a picture can be ready before it becomes visible. If the two can differ at a
frame boundary and a later step needs both, keep both in the owner's state. Restoring that
state must give the same next picture even if the caller skipped drawing the previous one.
Likewise, muting playback leaves the sound queue and the replies other models read intact.
Use the timing the spec supplies. A faster display or a slower audio device cannot advance
the model.

## Names and docs

- Rust follows the shared comment policy. When the brief calls for an explicit link to a
  spec entry, report its ID, source path and visible function. The root records the link
  and updates the spec's source references. The checker verifies the function and the crate's
  ownership of the entry.
- A type has a `Default` only where the spec gives its default value (a new file, an empty
  set). A stand-in for content a caller hasn't supplied gets a named constructor that says what
  it is, never a `Default` that reads as real content.
- One name means one thing in a crate: no type named like a variant of another enum or like
  another type in another module, and no one word for two quantities.

## Construction and ownership

- Give each variant a payload that can hold only its valid values. Constructors and decoders
  must accept the same range. Test the last valid and first invalid values in both paths.
  Use strict records when an unknown field would hide a mistake in a vector.
- Pass a choice as its enum or project it once into a narrower type. A receiver should
  never need to reconstruct the choice from several arguments. Give mutually exclusive
  actor reports their own variants. Keep independent effects in their original order.
- Match separately loaded lists once and reject missing partners on either side. Carry
  records or a type that guarantees the correspondence. Equal array lengths guarantee the
  counts only. Establish the order by construction or key. An assertion followed by `zip`
  leaves the lists independent. `Option::zip` combines optional values.
- For one answer per fixed key use an exhaustive match or a total keyed table. Include
  absence as a value when appropriate. Reject duplicates and missing keys on load.
  Keep ordered search for true priority and test two qualifying entries.
- Decode authored values into domain types directly. Reserve text for actual names and
  prose. Only the owner can turn an open name into a checked reference. Check saved names
  against the receiving owner on restore.
- Check fields determined by other input on admission, then derive them from the admitted
  data. Keep independent observations even when the expected answer happens to agree.
- Each promised test group must decode at least one case. A case promising a sequence
  must decode a nonempty series of actions paired with their expectations. A step can
  expect no effects. Exercise missing, empty and incorrect expectations separately.
- Share a quantity type when the constraints and permitted operations agree. Different
  limits or behaviour at a limit need different types. Use `From` for lossless conversion.
  Where constant evaluation precludes it, a public shared `const fn` may directly widen
  its sole typed integer argument if the entire range fits on every supported target.
  Use the bounded type's `COUNT` for the number of distinct values.
- Use `+` and `-` when the two domain types specify one operation for every input.
  A screen point plus or minus a displacement yields a screen point. Subtracting two
  screen points yields a displacement. Keep changes of coordinate system explicit.
  Name the exact ordered operand paths in `crates/clean/.clippy.toml`. Keep primitive
  arithmetic checked and test both ends of the range.
- A private copy of state may accumulate a change until it succeeds. Commit every carried
  value together. Test failure against each original value, as in
  `unsupported_standing_looks_leave_the_room_unchanged`.
- A model crate can define a trait for a pure conversion that another crate implements
  when owning the implementation would reverse a dependency. The save reader owns
  `SaveFormat` and game supplies the layout. Keep host effects outside the model.
- Select fixture tests in the runner. Once selected, a test must fail if it cannot load or
  validate a required input. See [fixture setup](#tests-with-private-inputs).

The `named-cases` check rejects unproven sequence pairing in model source and checks
fixture reads and construction across crates. It checks casts in clean, data, game and
import crates. It reports potential data modelling issues, partial indexing and long
signatures for review. Count the receiver and each input inside an anonymous tuple, including nested
tuples. Count a named domain type once. Exempt signatures required by external traits.
Keep the existing four-argument Clippy check while reviewing these reports.

## Tests with private inputs

Ordinary Cargo runs mark tests that need the player ROM as ignored. To run the importer
with those tests, set `SM_ROM` or supply rom/sm.smc and run
`cargo test --locked -p import --lib -- --include-ignored`.
A selected test fails if its input is missing, unreadable or invalid.

The fixture job runs ignored tests with the installed replay data. Two checks need a
specific capture supplied separately. Set `SM_REPLAY_CASE` to an indexed case ID and
provide the inputs for that case, or set `SM_FRAME_HUD_WRAM` to the qualified HUD capture.
Run the corresponding command from the checkout root.

```sh
cargo test --locked -p verify --lib indexed_recorded_case_receipt -- --ignored
cargo test --locked -p verify --lib complete_origin_restore_and_actual_tilemap -- --ignored
```

Nextest excludes these two checks by default. To select one, use
`--ignore-default-filter --run-ignored ignored-only` with its exact test filter.

## What the checks refuse

The G5 gate sets four arguments per function and
zero direct Boolean parameters or struct fields. Its native Clippy profile also checks nesting at
three and cognitive complexity at 15. The import checks enforce the following rules:

- No bare number other than 0 and 1 in the model's logic. Name it, or put it in `Rules` or a
  named constant. A constant that holds a number the spec gives is a fact of the spec, not one
  you invented.
- A constant's value may hold numbers while it states data: literals (a negative one included),
  other constants, enum variants, references, struct and tuple-struct literals, arrays, tuples,
  a constructor such as `T::new(..)` or `f(..)` given only data as its arguments, and a range
  whose two ends are literals or constants (`0x280..0x500`). A table
  of typed values such as `[Picture::new(0x009), Picture::new(0x000)]` or
  `Tile::new(Picture::new(0x00F), COLOURS_3, Flip::None)` is data. A value that also does
  something is logic, and its numbers are bare: control flow (`if`, `match`, loops, `?`), a
  block, a closure, a macro, a method call on a value (`Divisor::new(100).expect(..)`,
  `.unwrap()`), a field or an index, a cast, a range with arithmetic or a call at an end
  (`0..A + 1`), or any other operator but the minus of a negative literal (`A | B`). Where a constructor can fail, name its number in a constant of
  its own first (`Divisor::new(ENERGY_DIVISOR).expect(..)`).
- The value of each arm of a table `match` or each `enum_map!` row may hold numbers the same
  way (`Kind::Wave => 3`), when the `match` has two or more arms, no guard and no block arm,
  every pattern is `_`, a variant, a constant or a literal (`A | B` joins them), and no value
  reads a local or a field or computes. A number used as a key is still named (`TOP =>`, not
  `7 =>`).
- No `allow` attribute at all; every `expect` gives a `reason`. Outside tests, no `expect` names
  a lint the workspace denies by name, a denied group or `warnings`; a lint denied only through
  a group (such as `struct_excessive_bools`) may be expected with its reason.
- No `use` that imports an enum's variants outside tests (`use Kind::{A, B}`, `use Kind::*`):
  write `Kind::A` where it is used, so a reader always sees which enum a name belongs to.
  Crates written before this check may still hold such imports; when your work is imported
  they are refused in every crate your workspace holds, so remove any you find.
- No struct that only wraps one call's arguments (taken by one function, built only at its
  calls, with no methods).
- Modules import in one direction only: no module reaches itself through the modules it imports,
  by a loop of any length. Two modules naming each other is the shortest such loop; a module
  that names one which, through others, names it back closes a longer one.
- Use the crates your manifests name where they model the domain better than hand-written code:
  `enum-map` for a table with one entry per variant of an enum, `serde` to read text into typed
  records, `toml` for the vector files. Nothing else from outside std: no other crate, no feature
  of these beyond the ones the manifests turn on, no file, network, process or environment
  access, no `unsafe`, no build script. If another widely used crate is the standard tool for
  something your model needs and std lacks, ask for it in your report and say what it would
  model. Your own `cargo clippy` refuses the standard library's file, network, process,
  environment and terminal paths (`crates/clean/.clippy.toml`), and no attribute lifts that.
- Each crate's src/lib.rs begins with the line `#![cfg(not(doctest))]`. Keep it first and unchanged.
  It hides the crate from `cargo test --doc`.

## What a modern developer would expect

Write the code a developer of a 2D pixel-art game today would expect to find, and would know
their way around without being told. Use the field's common shapes and names wherever the spec's
behaviour fits them:

- **A character controller** for the player: her motion as velocity and position in fixed-point
  subpixels, stepped at a fixed 60 Hz timestep, with gravity, acceleration and caps as tuning
  parameters in `Rules`.
- **A state machine** for what she is doing: her states and the moves between them as rows, each
  move with its effects. The pose chart is these rows.
- **Input as actions** (jump, shoot, aim up, run), not raw buttons; the binding to buttons is the
  caller's.
- **Tilemap collision:** move and collide one axis at a time against a grid of tiles, each with a
  collision shape (solid, a slope with its surface heights, air of a kind); actors against actors
  as axis-aligned boxes.
- **Animation as clips:** named sequences of frames, with the durations a spec gives, and what
  happens at a clip's end; where a spec leaves timing out, so does the model. Drawing is someone else's: the model says which clip and pose, never which sprite.
- **Events out, not side effects:** what she touched or met is returned for the caller to act on.

Where the spec's exact behaviour departs from what these shapes would do on their own (a quirk),
keep the shape and state the quirk as its own named behaviour, rather than bending the shape to
hide it.

## Behaviours are named and switchable

Every behaviour in the spec is an entry with an id, and the spec's entries are the catalogue. The
model holds no copy of them. An entry is a `### <Id>` heading with these bullets:

```text
### <EntryId>                    UpperCamelCase, unique in the spec
- summary: <what the player sees>.        continued lines are indented two spaces
- kind: <kind>[ and <kind>]...            each one of: mechanic, quirk, timing, output, encoding
- switch: none | **Toggle**, <what> | **Parameter**, <what>
- checked: oracle (...) | constructed (...) | original only (...)
```

A `### ` heading with no `- kind:` line is a section, not an entry. Case, `**` and a closing full
stop don't count. A `checked:` line that starts `oracle` or `constructed` means vectors check the
entry; `original only` means only the original does.

- A **mechanic** is a deliberate game rule. A **quirk** is unintended behaviour the game has and
  the model reproduces. **Timing** covers slowdown and loading time. **Encoding** covers output
  quirks. An **output** is something the step reports for the caller to show or act on (which
  sprite, which cells she reached), not a rule of her motion.
- The model reads its values from a `Rules` value, whose reference profile holds the spec's vanilla
  values. A different `Rules` is an adjusted game.
- Most entries have the switch `none`. An entry is a `Toggle` only where the spec says so; the
  spec names the vanilla setting and the alternative.
- Every literal and every branch in the model traces to an entry id.
- Your domain has one test target of its own, `tests/<domain>_spec.rs` with the domain's dashes as
  underscores (tests/spec.rs in a crate that holds one domain under its own name), that holds the
  spec to its vectors with `vector_file::spec::check`. The check fails when an entry checked by
  vectors has no vector that cites it, or a vector cites a name the spec lacks. It is its own target
  because it reads `docs/`. The blind reviewer's copy leaves out every file that reads `docs/`, and
  it must keep the vector test. Write no catalogue module and no `BehaviourId` enum:

  ```rust
  const SPEC: &str = include_str!("../../../../docs/behaviours/<area>/<domain>.md");

  #[test]
  fn each_entry_is_checked_as_the_spec_says() -> Result<(), String> {
      let cited = vector_file::spec::cited(&vector_file::read("<domain>")?)?;
      vector_file::spec::check(SPEC, &cited)
  }
  ```

## The State

The model's State holds only what a later frame needs. The spec says, for each quantity it gives,
what reads it. Hidden memory the spec describes as behaviour ("after she lets go of run while
halted, her next step loses the dash") is yours to represent, as the smallest state that makes the
behaviour exact. Use enums with data and newtypes, never raw numbers for a mode or a kind.

## No fitting

- Every value comes from the spec's numbers or from `Rules`. Don't add a condition on a frame
  number, a position or a place that no spec entry names.
- If a vector won't pass and the spec doesn't say why, don't tune the model to make it pass. Report
  it as a gap with the vector, the field, the expected and actual values, and the entry you suspect.
  The spec is amended, and you implement the amendment in a later lane.

## The rules of this repository

- Write only in the existing crates under `crates/clean`: your domain's module in its area
  crate, and the neighbours you extend. They depend on each other, the standard library and the
  crates their manifests name; a new dependency between clean crates goes in a manifest, and
  your report names it. Your domain's own State and types go in your module. A module you add
  to `types` is a shared mechanism, named by what it holds, for a shape two area crates read;
  name it in your report, and the root lists it in MECHANISMS.
- End every commit message with the trailer `Role: implementer`, and use the spec's words and entry
  ids in it.
- Check each clean crate you changed with `cargo fmt --check`, `cargo clippy --all-targets --
  -D warnings` and `cargo test`, each with `-p <crate>`. The root runs the code rules and the
  scan on your branch.
- Read only what your session's settings allow.
- **Use nothing you remember about how the original game is programmed:** its code, its memory
  layout, disassemblies or annotated listings of it. Build only from the spec. If you notice you
  recognise something from such a source, say so in your report and don't use it.
