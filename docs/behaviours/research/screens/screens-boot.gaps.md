# Power-on gaps

Companion to the [boot timeline](../../screens/screens-boot.md).

### G1. Boot publication while the native work is in progress

The boot projects the whole logo hold on the cut reaching full. The native hold
word starts to change on the following work interval. On the movie row the
full fade cut is 32 and the comparison of holds begins at 33, where both have
119 left. Timeline restoration preserves the logical hold on either side.

The boot enters settling and resets its finished count on the upload completion
cut. The native clear spans that cut and two further cuts. Its finished count at
253 to 255 still reads 150, then both sides read 0 from 256 to the release.
[Decode and masks](screens-boot.decode.md#harness-contract) ·
[#1049 timing](https://github.com/JimLundin/sm-decomp/issues/1049)

## Checkpoint compatibility

The opening saves `PowerOnState` with its timeline position, light and finished
count. Checkpoints with the earlier stage encoding need a fresh run. The
power-on replay restores each cut through the title handoff with this encoding.
