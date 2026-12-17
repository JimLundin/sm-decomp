# The sprite budget: integration gaps

Where wiring [the spec](sprite-budget.md)'s model into the engine finds something that
doesn't fit (MODEL §5). The integrator files them; the observer answers them in the spec, or in
the spec of the domain the gap belongs to.

## The sprite budget in the engine

`game::production::sprite_budget` runs the model. The engine holds its State, the slots used so
far, as `NmiBatch::sprites`, a plain `SlotsUsed`. `restart_sprites` is the frame's begin,
`draw_sprites` hands the model each draw, and `finalise_oam` is the finish. A draw is checked
whole before it commits: the model steps a copy of the State, the encoder checks every placement,
and only then are the bytes written and the State moved on. `exact::oam` writes each piece's bytes
at the slot or setting the model gives.

Each call site passes the placing the engine used before this round: `Wrapping` for what
`draw_sprites` drew, `Capped` for the flight's objects and Ridley's door, and `Lone` for each lone
piece inside a draw. Each drawing domain's own round names its pictures' placing.

The engine uses the model's reference rules, 128 slots, which is the console's table. A rules
profile with another table size has no producer in the engine yet.

### G1. Three refusals are typed Unsupported

None is reached on a cached row; each is `production::sprite_budget::Refusal`, mapped into the
caller's typed fault:

- `PastTheReach`: the model refuses a lone sprite or a wrapping picture at the reach.
- `Unencodable(StrayWrite)`: a wrapping picture's first piece lands Beyond with its X ninth bit
  or size bit set (see [content and comparison limits](#content-and-comparison-limits)).
- `LeftoverPastTheEnd`: a producer's leftover X write (`write_clipped_puff_x`, the wall-jump
  dust) once the table is full, where the original's lands in the size settings. The write stays
  with its producer (samus-appearance), which finds the slot by asking the model where a lone
  sprite would go, without committing it.

### G2. Two changes from the engine's old rule, both unreached

- A wrapping picture's first piece at `u` of `S` or more now lands Beyond, as the original's does;
  the engine wrapped it to slot `u mod S`.
- A lone sprite past the table's end now lands Beyond; the engine dropped it.

No cached row fills the table before a lone sprite or a wrapping picture (decode notes), so the
receipt and the played runs don't see either.

### G3. Producers that refuse a picture reaching the table's end

Two producers refuse a wrapping picture that would reach the table's end before handing it over:
`production::weapons::draw_flying` (`Unsupported::BeamDrawing`) and
`production::blackout::body::prepare` (`Fault::StandingPicture`). Both ask the model through
`NmiBatch::reaches_the_table_end`, which is `TableSize::reaches_the_end`: `u + n` at least `S`,
the reach of `WrappingDrawWraps`. The engine holds no count of its own (#1353). The blackout's
check used to pass a picture ending exactly on the last slot. Each refusal is its domain's scope
limit; its round replaces it with the wrapped picture.

### G4. Two entries no indexed case witnesses

- `FrameBeginsEmpty`: the finish already leaves no slots used, so the begin decides the slots
  only on a frame drawn before the last one finished, an overrun cut (the decode notes count 588
  in 28 rows). No indexed case compares such a cut, and with the begin removed every case and
  played run still holds. A case through an overrun cut where the begin decides the slots would
  witness it.
- `CappedDrawStopsWhenFull`'s stop: ridley/ordinary-picture draws Ridley's door well below a
  full table, so it compares only the arm below it and doesn't claim the rule. The stop is
  witnessed by the played run `any-fly-to-ceres` 0-802 (fault `sprite-budget-flight-wraps`, first
  difference at cut 116, `flight.physical-oam`).

### G5. Draws that witness no budget rule

Discovery, the flashback, the intro's missiles and the warning clock encode a draw on a fresh
table through the model, so their cases claim no budget rule. The clock's `produced` fields
run game's encoder for the record and for the model alike.

### G6. The timer's placing

The escape's timer is drawn `Wrapping` for now, where this domain's sources list it among
`Capped`'s callers. interface-hud's round (#1010) names its placing.

## Content and comparison limits

- **A picture that starts on a full sprite table.** When a wrapping picture's first piece lands
  past the table's end (`PastTheEndLandsBeyond`) with its X ninth bit or size bit set, the
  original's writer reads its high-table index from past its bit tables and writes elsewhere in
  memory. The encoder refuses that draw whole, as `Unencodable::StrayWrite`, a typed
  Unsupported. With both bits clear the piece lands in the size settings as the original's does.
  A draw past the table's reach (`PastTheReachRefused`, where the original writes over the
  table's own count) and a producer's leftover X write once the table is full are refused the
  same way. No cached row fills the table before such a draw. See the
  [sprite budget's gaps](sprite-budget.gaps.md).
