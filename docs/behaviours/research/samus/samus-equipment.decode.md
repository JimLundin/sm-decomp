# Samus’s suit and spin: decode notes

Observer, adversary, integrator and root only.
The clean spec is [Samus’s suit and spin](../../samus/samus-equipment.md).

## EquippedSuitAndSpin sources and mappings

- Run progress decodes switched-on items from `$09A2` and owned items from `$09A4`. The four
  choices use Gravity `0020h`, Varia `0001h`, Screw Attack `0008h` and Space Jump `0200h` in
  `$09A2`. `$90:ECB6..ECD4` tests Gravity before Varia and writes the suit selection `$0A74`
  as Power `0`, Varia `2`, Gravity `4`. [Bank 90](https://patrickjohnston.org/bank/90/#ECB6)
- `$91:F624..F757` tests Screw Attack before Space Jump at an eligible spin selection. The
  pose in `$0A1C` is `19h` or `1Ah` for plain, `1Bh` or `1Ch` for Space Jump and `81h` or `82h`
  for Screw Attack. `$90:841D..8489` tests the two items in the same order at the wall-jump clip
  branch. The resulting step in `$0A96` is 3, 13 or 23 respectively. Movement and appearance
  own the opportunities that read these choices.
  [Bank 91](https://patrickjohnston.org/bank/91/#F624) and
  [Bank 90](https://patrickjohnston.org/bank/90/#841D)
- The spin cues are `31h`, `3Eh` and `33h` respectively, in library 1, allowance 6. The
  queue tail is `$0646` and its 16 entries start at `$0656`. Compare the newly written
  entries from the preceding tail through the advancing tail, modulo 16. Use the appearance
  producer's call to distinguish the request from transport. The appearance
  [decode notes](samus-appearance.decode.md#native-prefix-evidence-and-admission) cover the
  later transport comparison.

## Recorded inputs and observations

The vectors retain the memberships from `$09A2`, equal on both sides of the opportunity.
Decode the suit independently from `$0A74` and the spin from the selected pose or wall-jump
step. The cuts below are Requested. A fresh lsnes run from the locked seed and pads reproduced
the installed memory and frame stream byte-for-byte for these rows, with additional watches
on the suit stores and spin producers. The table gives the producer for each queued cue.

| Vector | Recorded row | Cuts | Suit and spin observation | Cue producer |
| --- | --- | --- | --- | --- |
| R-ceres-first-spin | `chain-any-0001-DF45` | 102 to 103 | Power. Turning on the ground gives way to the right plain spin | `$91:F6CE` |
| R-opening-spin | `chain-any-0003-DFD7` | 15 to 16 | Power. Running gives way to the right plain spin | `$91:F6CE` |
| R-varia-plain | `boss-phantoon` | 51 to 52 | Varia. The left plain spin is selected | `$91:F72F` |
| R-varia-screw | `area-maridia` | 264 to 265 | Varia. The left Screw Attack spin is selected | `$91:F752` |
| R-both-pairs | `samus-screw-attack` | 73 to 74 | Gravity wins over Varia. With both spin items on, the wall-jump clip advances from step 1 to 23 | `$90:847A` |

The suit choice is observed at the completed cut. The fresh watches identify the Power, Varia
and Gravity latch stores at the listed opportunities even when the preceding suit was the same.
The expected spin uses the pose or clip step. The queue and call site corroborate its sound.
The installed `samus-space-jump-chain` recording also has Screw Attack switched on. The Space
Jump-only arms use the constructed grid and a controlled original run.

The reference agrees with all 22 vectors. Across the five rows above and
`samus-space-jump-chain`, it matches 35 selected spin poses and one wall-jump branch, versus
16 of 36 for holding the preceding spin outcome. It matches 4,620 paired suit cuts, all with
the same suit on the preceding cut. The suit comparison therefore needs the precedence
controls to distinguish it from holding the previous suit. In private repeats of the first
Ceres spin, each of the 16 loadouts and two loadouts with all unrelated items set matched the
latch, pose and queued cue. Each repeat changes the input at the suit-selection call, restores
it after the spin request and keeps the preceding recorded cut. The zero-loadout repeat
reproduces the original stream.

### First spin sound on the Ceres path

The first `SpinStarts` witness after Ceres arrival is row cut 103. In the stitched
`any-power-on` run this is movie cut **8641** (`8538 + 103` in
[movie progress](../../../../scenarios/replay/movie-progress.toml)), at native lsnes video frame
8642. The previous row cut 102 still has the turning pose. The previous tail admits one new
`PlainSpin` as the pose becomes a spin. The installed baseline also plays from power-on through
cut 8642 and from the shaft seed through cut 104.

The native control with only Screw Attack switched on changes the cue to `ScrewAttack`.
The [required replay test](../../../../crates/verify/src/replay/played/tests.rs)
`first_spin_offers_the_equipped_cue` starts from the shaft seed and compares every restored
turn with live play. It checks the first spin and the Samus offer at cut 103, including the
allowance of six. A second comparison repeats Appearance with the same movement result,
figure and imported content. The regular items reproduce the live cue. Switching on Screw Attack in
`PlayerFrame` changes that cue on the same cut while the figure stays fixed.

## Hurt palette source

`$91:D8A5` changes the current sprite row `$7E:C180..C19F`. On odd counts 1, 3 and 5 it lays
the hurt colours. On even counts 2, 4 and 6
it uses the cinematic grey row during a cinematic. Outside a cinematic, `$91:D8F8` calls
`$91:DEBA`. That call reads equipped items `$09A2` at `$91:DEC0`, tests Gravity then Varia and
copies the selected suit's row via `$91:DD5B`. The ordinary suit-selection latch `$0A74` is a
different observation. These branches take their palette rows from `$9B:9400` for Power,
`$9B:9520` for Varia, `$9B:9800` for Gravity, `$9B:A380` for hurt and `$9B:A3A0` for cinematic
grey. [Bank 91](https://patrickjohnston.org/bank/91/#D8A5) and
[Bank 9B](https://patrickjohnston.org/bank/9B/)

| Pulse | Recorded row | First even count, before to after | Observed row |
| --- | --- | --- | --- |
| Ordinary Power | `chain-any-0006-E0B5` | 609 to 610 | Power |
| Ordinary Varia | `boss-phantoon` | 421 to 422 | Varia |
| Both suits switched on | `samus-screw-attack` | 130 to 131 | Gravity |
| Cinematic | `any-intro-2219` | 169 to 170 | Cinematic grey |

The fresh watches bracket the palette call on each pulse. All 16 colours of the current row and
its CGRAM publication matched on all 24 opportunities in the table's four six-step pulses.
The unmodified ordinary recordings agree with both equipment and
the latch at the sampled opportunities. Separate native controls at `chain-any-0006-E0B5:610`
changed only the operands at the pulse's suit call and restored them on return. Power equipment
with a forced Varia latch still published Power. Varia equipment with the Power latch published
Varia, and both suit items with the Power latch published Gravity. All three controls aligned
with the unchanged preceding and following pulse cuts. These controls distinguish the original
source. They supply no new played input provenance for the model's hurt opportunity.

Played `room_inputs` takes the preceding cut's `$0A74` through
`verify::replay::appearance::suit_and_grapple`, which only admits Power.
`game::production::played::samus::frame_inputs` uses it for `PulseObservations::suit`.
The ordinary dry rule reads the completed selection. The model takes that reading and the
pulse suit independently. The scoped played cases hold Power. Producing the pulse's live input
and driving the completed selection at the current opportunity remain
[appearance gaps](samus-appearance.gaps.md#the-engine-wiring).

The restart sound at count 40 is a different branch. `$91:D94C` dispatches to `$90:F41E`,
which reads the active spin pose or the wall-jump clip step ranges below 13, 13 to 22 and 23
or above. The offers at `$90:F459`, `$90:F462` and `$90:F46B` use allowance 9.
The fresh `samus-screw-attack` record takes this path at cuts 341, 410, 504, 550, 773 and 841.
The active Screw Attack pose and the equipment agree at all six. The retained model uses
equipment and allowance 6. C-hurt-restart-equipped sets Screw Attack with a plain spin and
compares the cue and allowance. Six to eight queued cues also distinguish admission under
the two allowances when sound is permitted. [Bank 90](https://patrickjohnston.org/bank/90/#F41E)

## Equipment and appearance

[Session](../../../../crates/clean/session/src/progress/inventory.rs) carries the switched-on items.
The played adapter still seeds the room's items from the recording. At the start of a
[player turn](../../../../crates/clean/player/src/frame.rs),
[Equipment](../../../../crates/clean/player/src/equipment.rs) selects the suit and spin once.
It serializes the item set alone so a restored choice always follows its items.

- [Movement](../../../../crates/clean/player/src/movement/samus.rs) selects the sprite for the
  action
  and facing. Varia and Gravity share the front-facing art.
- [Appearance](../../../../crates/clean/player/src/appearance/sounds.rs) uses that turn's spin for
  the
  wall-jump branch, the spin-start cue and the retained hurt restart. The ordinary palette and
  the hurt pulse still take separate suit observations.
- [Pose art](../../../../crates/data/src/assets/samus/map.rs),
  [clips](../../../../crates/import/src/samus/clips.rs)
  and [drawing](../../../../crates/game/src/production/played/samus_picture.rs) use the selected
  figure.
- [Room loading](../../../../crates/clean/rooms/src/loader/turn.rs) and
  [arrival](../../../../crates/game/src/production/played/arrival.rs) use the same
  [suit selector](../../../../crates/clean/types/src/suit.rs) to choose a
  [palette row](../../../../crates/clean/rooms/src/loader/content.rs).
  [Ordinary room admission](../../../../crates/game/src/production/played.rs) currently accepts
  Power.

Under MODEL 43 the suit is shared by two area crates, Player and Rooms. Player alone uses the
spin for movement and appearance. Scenes receives the selected row.
