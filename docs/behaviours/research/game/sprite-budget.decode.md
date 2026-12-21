# The sprite budget: decode and harness

Companion to the [sprite budget](../../game/sprite-budget.md). Keep this note outside confined
exports.

## Sources and ownership

The slots used `u` is the OAM stack pointer at $7E:0590, in bytes: `u = [$0590] / 4`. The table
is the shadow OAM's low table at $7E:0370..$7E:056F (128 entries of 4 bytes), then the high table
at $7E:0570..$7E:058F (32 bytes, 2 bits per sprite). `Beyond(k)` is a 4-byte write at
$7E:0570 + 4k, which lands in high table bytes `4k` to `4k + 3`, the X ninth bits and size bits
of sprites `16k` to `16k + 15`. The reach `R = 136` is where such a write would reach $7E:0590,
the pointer itself.

| Entry | Source |
| --- | --- |
| FrameBeginsEmpty | `STZ $0590` at the main game loop [$82:8957](https://patrickjohnston.org/bank/82#f8957), and at $80:84FF and $82:8299. Game's `NmiBatch::restart_sprites`. |
| WrappingDrawTakesTheNextSlots, WrappingDrawWraps | Every spritemap writer of bank 81 except $879F and $8853: [$81:891F](https://patrickjohnston.org/bank/81#f891F) (menus), [$81:89AE](https://patrickjohnston.org/bank/81#f89AE) (Samus, bubbles, diving splash), $81:8A37 (flare), $81:8A4B (projectiles), [$81:8A5F](https://patrickjohnston.org/bank/81#f8A5F), $81:8AB8, $81:8B22, $81:8B96, $81:8C0A, $81:8C7F (enemies and sprite objects). Each loads `X = [$0590]` with no check, writes the entry at `$0370,x`, then `X = (X + 4) & $01FF` and stores `X` at the end. Each returns before writing when the map's count is 0, except $81:8A37's entry into $81:8A5F, whose flare maps are never empty. |
| CappedDrawStopsWhenFull | [$81:879F](https://patrickjohnston.org/bank/81#f879F) and [$81:8853](https://patrickjohnston.org/bank/81#f8853): return when the count is 0, then return when `[$0590] & $FE00` is set, and after each entry store `X + 4` and return when it reaches $0200. Callers: the timer ($80:9FB3), the options menu, the boot logo, the cinematic sprite objects ($8B:9746, $8B:9799) and Ceres Ridley's baby and door hook ($A6:A2F2). Game's `Placing::Capped`, which `production::sprite_budget` hands the model as a `Capped` draw. |
| LoneSpriteTakesTheNextSlot, PastTheEndLandsBeyond (lone) | [$90:868D](https://patrickjohnston.org/bank/90#f868D) (Samus's chest sprite, facing forward in the power suit) and [$90:8AC5](https://patrickjohnston.org/bank/90#f8AC5) (atmospheric graphics): `LDX $0590`, three 16-bit stores at `$0370,x`, `$0371,x` and `$0372,x`, then `[$0590] = X + 4` with no wrap. Game's `intent::Placing::Lone` piece, which `production::sprite_budget` hands the model as a `Lone` draw of its own. |
| PastTheEndLandsBeyond (wrapping) | The same writers as WrappingDrawWraps: the first entry is written at the unmasked `X`, so at `X` from $0200 it lands in the high table; the mask applies from the second entry on. |
| PastTheReachRefused | At `X` of $0220 the lone writer's first store lands on $7E:0590 itself, and the wrapping writers' on $0590 and the bytes after it. |
| LeftoverSlotsShowNothing | [$80:896E](https://patrickjohnston.org/bank/80#f896E): when `[$0590]` is below $0200 (signed compare), jumps into an unrolled run of `STA $0371 + 4i` with $F0 from entry `[$0590] / 4` to 127; in both cases `STZ $0590`. Game's `NmiBatch::finalise_oam`. |

More writers, by placing:

- **Capped with one piece:** the projectile trails, $90:B6EC, $90:B752, $90:B792 and $90:B7CB.
  Each skips its sprite when `[$0590] >= $0200` and otherwise writes one entry with no wrap.
  A projectile domain gives them `Capped`, `n = 1`, never `Lone`: `Lone` would land them Beyond
  at `u >= S`, where the original drops them.
- **Lone:** the debug game-over menu's tile at
  $81:9047, one unchecked 4-byte entry and `[$0590] += 4`.
- **Begin, bank 8B:** the cinematic frames clear the pointer at $8B:8078, $8B:816A, $8B:830E,
  $8B:8442, $8B:9155, $8B:92EF, $8B:9316 and $8B:9340, as FrameBeginsEmpty.
- **Out of this milestone** (the ending; owner: the ending's screens domain, when its round is
  planned): the shooting stars at $8B:E8F7, a run of unchecked lone sprites; and the large-sprite
  finish at $8B:8ED9, which hides the same slots by X $180 instead of Y $F0 (its pointer
  overwrite is unreached, since its counts are $40 and $80). The debug version display at
  $8B:8697 is debug only.

Leftover writes, the producer's (spec, Leaves to others): $90:8AE4 writes an atmospheric's X
word at `$0370,x` before the Y checks at $90:8AF1 and $90:8AF6 reject it, and the trails do the
same ($90:B700 before the check at $90:B70D, below $0200 only). Game carries this as
`NmiBatch::write_clipped_puff_x` (`production::sprite_budget`), which asks the model where a
lone sprite would go without committing it. At `u >= S` the atmospheric's write lands at
high-table byte `4(u - S)`, which game refuses as a typed Unsupported (`LeftoverPastTheEnd`).

Placings in the engine today: each call site passes `NmiBatch::draw_sprites` its placing,
`Capped` for the flight's objects and Ridley's door and `Wrapping` for every other picture, and
a `Placing::Lone` piece is a `Lone` draw of its own.

## RAM mapping

| Quantity | Source | Comparison |
| --- | --- | --- |
| `u` | $7E:0590 / 4 | 0 at a cut that follows the frame's finish, which clears it before the wait for NMI. Nonzero at 593 cuts in 28 of the 63 cached rows: 588 overrun (lag) cuts and 4 cuts without NMI (`any-power-on` frames 0 to 3, $5555 before the game sets RAM), where the frame's drawing is still under way, and one requested cut (`chain-0220-D017` frame 477, $14) taken at a wait inside the frame before its finish. See the harness note. |
| a piece's `Slot(s)` | shadow OAM entry `s` at $7E:0370 + 4s, and its high-table bits | The encoder's bytes at that entry. |
| `Beyond(k)` | $7E:0570 + 4k .. + 3 | The encoder's bytes there. |
| hidden slots | the Y byte $7E:0371 + 4s = $F0 for `s` from `u` to 127 | Y only; the other three bytes keep what the entry last held. |

## Recorded vectors

- **R-flight-stars**: row `any-fly-to-ceres`, frame 100. One cinematic sprite object is placed
  (slot 15, the rushing stars), its map 25 entries. The shadow table shows entries 0..24 with
  the map's tiles and entries 25..127 at Y $F0.
- **R-flight-full**, **R-flight-full-second**: row `any-fly-to-ceres`, frames 116 and 117. Five
  objects are placed (slots 11 to 15), drawn in the flight's order: large asteroids (19
  entries), station (41), small asteroids (16), vortex (36 on frame 116, its second picture of
  33 on frame 117), distant stars (25). The request is 137 or 134 entries; the shadow table
  holds the first 128 of them in that order, with no entry at Y $F0. The piece counts come from
  `import::flight::sprite_pictures`.
- **R-door-early**, **R-door-busy**, **R-door-shaking**: row `chain-any-0006-E0B5`, cuts 7, 682
  and 1264, with the incoming counts 5, 59 and 41 from the native writer trace in
  `verify::replay::played::ridley_picture_slots`, which asserts the door's 8 entries at those
  slots and the count after them.

No cached row wraps the table, fills it before a lone sprite or a wrapping picture, or reaches
its end through a wrapping picture: across the 63 rows of the replay data cache (40,898
frames), only `any-fly-to-ceres` (686 frames, all capped) and `any-power-on` (frames 0 to 4 and
256 to 257, before the game sets the table up) show entry 127. The wrapping, beyond and refusal
vectors are constructed from the bank logs above.

## Reference model

$TEMP/collab/sprite-budget-1012/model.py agrees with all 54 vectors (6 recorded, 48
constructed, 14 of them adjusted). Planted faults fail their vectors: the first piece past the
end placed at `Slot(u mod S)` fails 4, hiding slots at `u` of `S` fails 4, the refusal moved one
past the reach fails 3, and a capped draw on a full table giving no unshown pieces fails 3.

Per frame over `any-fly-to-ceres`: on the 770 frames whose placed objects are the rushing stars
alone or the five drifting ones, all in range, the model's table (each slot's tile, or nothing)
equals the record's on 770; a do-nothing model, the frame before's table, on 83. Over all 63
cached rows the shown entries form one run from entry 0 on 39,906 of 40,898 frames; on the other
992 an entry below the last shown one is at Y $F0, as a producer's own hidden piece is
(`NmiBatch::draw_room_effect` gives off-screen pieces Y $F0). They are not attributed frame by
frame.

## Harness note

The domain's outputs are placements, so the replay compares them through the encoded table:

- **Compared:** the shadow OAM at $7E:0370..$7E:058F at a cut that follows the frame's finish,
  and the physical OAM after its upload, as the indexed cases that cover sprites already do.
- **Cuts mid-frame:** at an overrun cut, a cut without NMI, or a requested cut at a wait before
  the finish (the 593 cuts of the RAM mapping), the shadow table holds a frame partway drawn.
  There the harness compares the physical OAM only, which that frame's NMI did not upload, and
  masks the shadow table and $0590 by the named reason "the frame's drawing is under way at the
  cut". The engine's own frame state names the reason (a begin with no finish yet), never the
  values compared.
- **Skipped:** $7E:0590 at a cut that follows the finish, which has cleared it.
- **Masks:** none of this domain's own. Entries past `u` keep their X, tile and attributes from
  whatever last wrote them; the encoder (`exact::oam`) writes only Y there.

Two refusals, from the root's rulings:

- **The stray write.** When a wrapping picture's first piece lands Beyond (`u` from $0200 on
  in bytes), the original indexes its X-ninth-bit and size tables at `$81:859F,x`, `$81:839F,x`
  and `$81:83A1,x` past their $200 bytes ($81:89DC, $81:89ED and $81:8A03 in $81:89AE, and the
  same in each wrapping writer). That reads a pointer from code bytes and makes a stray
  read-modify-write elsewhere in the data bank (a ROM bank for several writers, $92 in
  $81:89AE), only when the piece's X ninth bit or size bit is set. The encoder refuses that
  case as a typed Unsupported, and the integrator adds a gap entry
  naming it. With both bits clear the piece's four bytes land at high-table byte `4k` as usual.
- **The reach.** A `PastTheReachRefused` refusal becomes a typed Unsupported in the engine: the
  original's write there lands on $0590..$0593, the pointer itself.

Game routes every `NmiBatch` placement through the model (`production::sprite_budget`):
`restart_sprites` is the begin step, `draw_sprites` hands it each draw with its placing, and
`finalise_oam` is the finish. The encoder keeps the byte layout: a piece's
four low-table bytes, its high-table bits and, for `Beyond(k)`, its four bytes at high-table
byte `4k`.

## Integration references

- [game/src/production/sprite_budget.rs](../../../../crates/game/src/production/sprite_budget.rs)
  - `FrameBeginsEmpty` (`NmiBatch::restart_sprites`)
  - `LeftoverSlotsShowNothing` (`NmiBatch::finalise_oam`)
  - `WrappingDrawWraps` (`NmiBatch::reaches_the_table_end`)
