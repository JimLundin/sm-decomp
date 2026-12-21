# Landing Site receiving cut, decode and replay evidence

Companion to the [receiving contract](../../world/world-landing-load.md). Observer and integrator
material.

## Coordinates and authority

The authority is movie frame **15,196**, cut 0 of `any-zebes-arrival`. The previous
cut is movie 15,195, cut 2,123 of `chain-any-0011-DF45`. The cache's emulator video
frames are 15,197 and 15,196 respectively. Treat the row's cut 0 as a continuation
observation from the running flight in integrated replay. A scoped lane can explicitly
admit the earlier departure state and receive the same platform input.

The receiving cut is `VblankWithoutNmi`. Its CPU address is $82:8327, the next
instruction address while the second direct graphics DMA still owns the bus. The next
instruction has not reset the tilemap VRAM address. A finished-frame boolean by itself
loses the distinction between opening the load, continuing it and publishing NMI.

## Owners and source joins

| Responsibility | Source evidence and available production path |
| --- | --- |
| LoadSelectsCrateria | $82:8948..896B runs common work setup and $894F draws RNG before dispatch. The receiving cut advances the existing `shared_random::advance_random` rule once. The completed count at $05B6 holds. The previous flight cut has already set loading flow $0998 and full health. The current flight recipe returns `LandingSiteLoader` before inspecting cadence when the request is pending. T1 needs a distinct work opening and progress receipt. A lack of completion is insufficient to advance or hold work. |
| LoadSelectsCrateria (destination and explored map) | $82:801D..804E selects the Landing Site branch from $7E:D914. $079F becomes Crateria and $078B becomes its cutscene entrance. $80:858C..85B5 copies stored Crateria bytes $7E:CD52..CE51 to $07F7..08F6 and the saved map-availability byte $7E:D908 to $0789. $80:C437 runs later. Use the typed destination already supplied by the flight. The reusable load-station table importer currently selects Ceres's first index. Importing the distinct Landing Site entrance for later room placement is separate work. HUD `NewArea::Entered` can receive the current explored bitmap. `data::map::MapCells` provides its bitmap projection. `session::progress::Progress::maps` tracks status; per-area visited cells need their own carried data. |
| LoadingStaysBlank and LandedViewPrepared (settings) | $82:819B..81DC sets controller auto-read, disables NMI/IRQ and HDMA, zeroes IRQ timers and sets fast ROM. Verify mirrors $84..86 because lsnes's PPU snapshot omits those CPU fields. $82:81DD..8299 writes gameplay settings to the PPU and its mirrors, including `$82:8207 STZ $2106 / STZ $57`, which turns off the flight's mosaic ($01 at 2,123, $00 at 15,196; the spec's "no mosaic"). It resets the WRAM object index $0590 (the spec's "no sprites are waiting for the next publication"; game's `batch.sprites`). `$82:81EE..81FD` also sets the OAM address to 0 and writes two zero bytes: the first object's low x byte and its y. The ninth x bit in the high table is kept, so an object at x ≥ 256 would stay past the first screen width. This happens under forced blank and the next OAM upload overwrites it, so the player never sees it: it is encoding, owned by game's encoder with the OAM byte layout (`clear_first_position`, which must keep the ninth x bit), and not in the spec. In the records the first entry goes `80 f0` → `00 00`. `Video` separates live memory, current registers and the next NMI batch. Use direct writes to live state and carry the last publication. A shadow-only write or a whole OAM clear misstates the cut. |
| LandedViewPrepared (maps) | $82:829C..82C4 uses $80:83F6..8408 to fill 1,023 words of the buffer at $7E:3000 (the spec's second prepared map) with zero and 1,023 words of the buffer at $7E:4000 (the first prepared map) with $006F. It then overwrites the first map's first 127 words with $2C0F. The two boundary words at $37FE and $47FE remain inherited. Spec tile names: top band tile = tile $00F (word $2C0F: row 3, priority set), first blank tile = tile $06F (word $006F), second blank tile = tile $000 (word $0000). No word has a flip bit (the spec's "unflipped"). The maps are named by role, not by layer. `$82E2`'s later uploads read $7E:4000 twice: $1000 bytes (2,048 words) to the BG1 tilemap and $800 bytes to the BG3 tilemap at VRAM $5800, where the 127 top-band cells form the HUD band of a 32-wide BG3 map. $7E:3000 goes to no layer in this load: it is a shared work area that the options screens ($82:ECC2 and others), the map ($82:BEAB) and a door transition queue ($82:9617) also fill. The spec keeps its fill as carried state for later work. Game's `ShadowTilemaps { bg1, bg2 }` labels are a guess and should follow the spec's roles. The tile numbers are content that game supplies; the colour row, priority and extent are the spec's. The first BG1 tilemap VRAM upload starts only after this cut. Prepared buffers, or their equivalent typed authoring data and inherited tails, are later transfer inputs. |
| LoadProgresses | $82:82E2..8322 and $80:91A9 configure and use channel 1, increasing source addresses within the bank and alternating the two VRAM byte ports, incrementing the word after the high byte. The standard BG3 asset is $9A:B200 length $2000, VRAM word base $4000. The standard sprite asset starts at $9A:D200, transfer length $4000, VRAM word base $6000. The [standard sheets](#standard-sheets-at-the-output-boundary) supply HUD graphics to the HUD page and common sprite graphics to the sprite page. The direct transfer carries unfinished work across cuts. |
| Deferred work | $82:8325 onward uploads the two tilemap spans. $82:8054 onward initializes the palette, Samus and the room. $82:808C re-enables NMI later. The existing `room_loading::load` and station/room geometry formats are useful at that later phase. `screens-arrival` begins the Ceres arrival and owns its cutscene, not this transfer. `play_time` is the gameplay clock, not T1's load pacing. |

At this cut the display is forced blank. The source sets gameplay object sizes 8×8/16×16,
base $6000, BG1/2 graphics base $0000, BG3 graphics base $4000, BG1 tilemap $5000
64×32, BG2 $4800 64×32, and BG3 $5800 32×64. BG4 keeps no visible layer. There is no
window or colour math, and fixed colour is black. Compare the matching encoded
registers and mirrors. Preserve actual scroll and affine register contents from the
flight, as well as its cleared affine pose/matrix mirrors. The snapshot covers no
NMI commit. It cannot prove sub-byte latches, CPU scratch, open bus or displayed pixels
beyond forced blank.

## Bytes, progress and restoration

The [pinned emulator's DMA pipeline source][dma-source]
orders address selection, acceptance and bus write. Selecting increments the source
register before the read. Accepting a byte pushes it into the pipeline, commits the
previous pending write, and decrements count after the transfer step. Draining a
completed channel writes its final pending byte. This explains the three different
offsets at the receiving cut. Channel 1 has selected the read at sprite byte offset
3,246, so its source register has advanced 3,247. The remaining count shows 3,246
accepted bytes. The first **3,245 bytes** are committed to VRAM. The pending byte is
offset 3,245, the high byte of the partially written word. The carried high byte
remains in VRAM until that pending write commits. The record does not expose the
selected read's sub-byte clock position or latch internals. Use accepted/selected
observations as a scoped T1 input, or let the live scheduler produce the same phase.
A scoped case must declare this borrowing and must not claim movie-only T1 timing.

Verify full VRAM after that write against the receiving cut. Build expectations from
imported assets plus the prior state; never copy the receiving image into the model.
The unmodified ranges include both standard tilemap destinations, every sprite byte
from the held high byte onward and all earlier unrelated bytes. A byte being identical
in asset and previous VRAM is not evidence that it has transferred. In this witness,
6,619 bytes differ across BG3 and the sprite prefix, but the complete transfer extent
is larger. The held model misses those differences.

The joined departure comparison reads the sprite destination before the transfer, at the
receiving cut and at the next native cut. The last changed byte in the first interval lies
immediately before the first changed byte in the second. This fixes the committed length
and identifies the pending byte by the value subsequently written at that location. The
successor supplies expectation data only. The source address register records read selection.

For a restoration check, save during the split word and advance the original state
and its restored copy under the same following transfer opportunities. Compare
pending identity, committed count, byte parity, retained bytes and phase before and
after. Keep exact T1 phase separately if later placement depends on elapsed clocks.
The admitted continuation operates inside the immutable ROM portion. The source
bank's offset wraps after $2E00 sprite bytes and the remaining $1200 reads mapped low
WRAM in the same bank. Those later reads need the process's live carried bytes at
their own opportunities, including work since the preceding cut. Neither a linear
ROM continuation nor a snapshot transplanted from a later arrival seed is valid.

## Earlier data and replay admission

The scoped proof uses shaft cut 1,004 (movie 14,076) for inherited VRAM and the shared
random sequence. Apply the existing imported rear ship map to its low-byte lane, the
flat page and the flight tile/sprite page from $8B:C6D1..C732. This reconstructs all
65,536 bytes at 2,123. The high bytes of the affine map region and all gaps are
inherited. In an uninterrupted run the preceding explosion and flight supply this
state directly; the receiving verifier supplies no next-state VRAM.

The first work opening in the flight setup occurs on overrun cut 1,005. The RNG draws
there, holds through cut 1,014 when that work finishes, and draws on each subsequent
work opening through 2,123. The loader draws once on 15,196. The stored Crateria
explored bitmap and map flag already come from shaft cut 0, movie 13,072, and are
clear in this witness. The outgoing active bitmap has explored Ceres cells.
Constructed nonempty maps distinguish copying the selected stored map from guessing
zero or copying another area's storage. The scoped proof uses carried departure
palette, OAM, room/door/placement, energy and completed count. Integrating those
preservation checks requires the evolving production owners. Keep first-OAM-pair
direct writes separate from the earlier mask for off-screen flight OAM.

The receiving comparison can grow at this cut with precisely the stated transfer
timing borrowing. Movie-only timing and continuation after source wrap, tilemap
uploads, room initialization, palette initialization and landing play are separate
obligations. A mask of the partial sprite range reduces the claim and must be named.

## Witnesses

- Recorded pair: 15,195 requests the load and 15,196 dispatches it while unfinished.
  Compare work counters, full energy, room, entrance, map, PPU registers and mirrors,
  CGRAM, initial low OAM pair, prepared tilemaps, DMA cursor and full VRAM.
- `L-recorded` is that pair as a vector: area, entrance, map, count, energy, random, phase,
  uploads, accepted count (3,246, from channel 1's remaining count), display settings
  (INIDISP, OBSEL size bits, BGMODE, TM, TS, windows, colour math, SETINI) mosaic and both prepared
  maps' runs. Source fields: area $079F, entrance $078B, room $079B ($DF45, held; the vector's
  "Shaft"), finished $05B6, energy $09C2, random $05E5, map flag $0789, active map $07F7..08F6,
  first prepared map $7E:4000, second prepared map $7E:3000. Its `before` states the flight's
  display at 2,123 (INIDISP $80, OBSEL $03, BGMODE $07, MOSAIC $01, TM $10, the rest 0), the
  stored Crateria map (empty, flag 0) and the content lengths: HUD graphics $2000 = 8,192 bytes,
  sprite graphics $4000 = 16,384, readable sprite source $2E00 = 11,776.
- `L-open`, `L-no-finish` and `L-no-work` separate the load beginning from a held frame and
  a finished frame; `L-other-target` rejects the wrong destination; `L-map` uses a non-empty
  stored map and a cleared flag. `L-display` and `L-held` check the settings, live and
  queued, against an untouched flight; `L-colour` keeps queued colour writes (game's
  `batch.fixed_colour`, the next NMI's COLDATA writes) while the live colour is black;
  `L-layers` and `L-layers-wait` check the fills and the kept last cell.
- `L-resume`, `L-reopen`, `L-drain`, `L-full-undrained`, `L-early-drain`, `L-before-open`,
  `L-past-length`, `L-within-source` and `L-past-source` are phase vectors; game's
  `Fault::Work`, `Fault::Dma` (position and source) map to "refused" and "Unsupported".
  `L-length-and-source` is past both the length and the readable source and is refused, as
  game's `validate` checks `Position` before `Source`. `L-ready-open`, `L-ready-progress` and
  `L-ready-drain` follow game's refusal of anything in `Ready` (`_ => Err(Fault::Work)`); the
  original has no counterpart, since its next work after `Ready` is the tilemap uploads. An
  opening for another destination is not this load's receipt (`L-other-target`, refused 0),
  though game returns `Fault::Work` for it; the adapter maps that.

### The byte rule stays in game

The spec's model decides only which upload comes next, from which content to which
destination, and when the load is ready. The byte pipeline (commit one behind, low byte
first, word advance after the high byte, the final pending byte written at drain) is DMA
hardware encoding owned by game's encoder, `game::exact::direct_dma`, which `room_video.rs`
shares. The integration witnesses for it are the split-word, restore and drain checks in
verify's replay/landing_site.rs, built on the Bytes section above. So are the VRAM word
bases, map dimensions and OBSEL base bits (`Registers::set_gameplay_tile_layout`).

The reference reconstructs all 65,536 carried VRAM bytes from the earlier seed and
assets and matches the RNG on all 1,120 flight cuts from that same seed. It matches
24/24 receiving and restoration check groups and all 10 invented examples. An early
drain or early tilemap write fails full VRAM at 15,196. Retaining the old map, changing
the finished count or replacing the room each fails that field on the same cut. A
missing pending byte fails the split-word restoration example. Premature dispatch and
restarting an open upload fail their own negative examples. The scoped continuation
uses two additional accepted reads from the same asset on both the running and the
restored State. It compares the resulting prefix, untouched suffix and complete State.

[dma-source]: https://raw.githubusercontent.com/higan-emu/higan/v085/bsnes/snes/cpu/dma/dma.cpp

## Standard sheets at the output boundary

The [importer](../../../../crates/import/src/landing_site.rs) decodes the BG3 and common
object sheets into pixels. The [room encoder](../../../../crates/game/src/exact/encode/room.rs)
packs them when starting the transfer. The object sheet ends at the bank boundary.
Continuation then needs the mapped bytes supplied by the caller. The Ceres witness
supplies those bytes. Power-on still stops at the first unsupported Landing Site wrap.

**LEGACY** The independent [source check](../../../../crates/verify/src/replay/landing_site.rs)
uses the cartridge position while the interrupted channel still exposes its source
cursor and a pending byte. It reads the original span independently of the encoder.
