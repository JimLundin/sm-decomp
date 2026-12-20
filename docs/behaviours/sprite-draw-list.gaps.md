# The sprite draw list: gaps

Where [the spec](sprite-draw-list.md) leaves a question open, or where moving a domain onto it
will meet something the spec doesn't say yet (MODEL §5). The observer answers each in the spec,
or in the spec of the domain the gap belongs to, before that domain moves.

## G1. The countdown in the elevator's and the blackout's frames

The play row draws the countdown after the actors' turns; the elevator's and the blackout's
frames draw it before them as well. Whether those frames draw it a second time in its usual
place is not settled from the listings alone. Owner: interface-hud and screens-blackout, from
the records of `chain-any-0011-DF45` around the elevator, before either moves.

## G2. Ridley's body-part migration

Ridley's [ordinary body](boss-ceres-ridley.md#bodyparts) now makes one wrapping
offer per part. The part-origin window accounts for the carry, and the extended
actor clip includes size when it carries into the row. On `chain-any-0006-E0B5`
cut 1083 the slot witness compares all twelve body entries at slots 14 through
25 in the prepared and displayed tables. The complete fight picture checks at
cuts 682 and 702 remain separate. Other layers at cut 1083 are outside this
body-span check.

## G3. An art base past the last picture

`SpriteArtBaseCarries` resolves the picture, row, priority and flips independently
for each constructed piece, wrapping at the top of its packed look. The native
writer can carry beyond the packed look into its subsequent cursor or pointer
arithmetic. No shipped art is known to reach that overflow. Admission of source
content beyond this boundary belongs to its importer.

## G4. Lone pieces' columns

The lone writers store a piece's X low byte, Y, picture and attributes and leave the high
table's X ninth bit and size bit as they were. The spec gives a lone piece its clip's column
from 0 to 511, which matches whenever the bits were clear. Owner: samus-appearance (the chest
piece) and the atmospheric effects. The encoder owns the carried settings. Read
final column and size through publication.

## G5. A producer's leftover write at the next slot

The budget's spec leaves to a producer the column it writes into the next slot without taking
it (the wall-jump dust, a shot's trail), which needs the slots used at that point in the frame.
The draw list orders the whole frame at once, so this write becomes a request kind of its own
(a leftover column at the next slot, taking none), added with its vectors when samus-appearance
or weapons-projectiles moves.


## Round 2 interface follow-up

- **Explosion origin policy.** Flight windows draws outside rows −128 through 382.
  Explosion refuses an out-of-range origin outside 0 through 255, including on a
  stalled cut. Preserve that constructed refusal and atomic State until a separate
  ruling changes the boundary. No original shipped cut reaches it.
- **Restored scene samples.** Explosion checks its [burst
  cursors](screens-explosion.md#restoredburstcursor)
  before reporting held descriptions, including when publication is pending.
  The existing Flight vortex restoration uses its own program and remains a
  separate consumer boundary.
- **Final location after publication.** The draw-list view reports surviving
  ordinary points. Carried settings and beyond-table writes can change final
  column and size, and the renderer determines covered pixels. Compare published
  settings and selected geometry independently at the encoding boundary.
- **Native overflow outside supported settings destinations.** The budget's
  configured reach is a model limit. Keep the exact publisher's destination
  validation and last committed picture on failure. See
  [the sprite budget's gaps](sprite-budget.gaps.md).
- **Consumer ownership.** Discovery supplies the ordered picture groups. The game
  encodes them with the room and caret. Reversing the layers changes published
  sprite memory at cut 1299. The countdown and Samus share the group publisher,
  which checks placement and the outgoing cursor before clearing any settings.
- **The shared vector runner.** This is the independent tooling slice of #1440.
