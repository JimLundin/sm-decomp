# Brightening order evidence

This observer material is outside the confined export.

Read the lean-cache previous and current WRAM at each cut. The game is
passing while 0998 equals 11. Its brightening phase is E737 in 099C. C400
is the shade numerator. The occupied enemy ID is 0F78 and the per-instance
frame counter is 0FA4, with a stride of 64 bytes. An actor increment in
the observations means a stable occupied slot advances by one, with
16-bit wrap. The global completed count is 05B6. Report counts, not game bytes.

- R-ordinary-interrupted: chain-any-0003-DFD7, 305–309.
- R-ordinary-boss-door: chain-any-0005-E06B, 281–285.
- R-shaft-interrupted: chain-any-0010-DF8D, 239–243.
- R-ordinary-same-cut: chain-any-0003-DFD7, 343–344.
- R-boss-door-same-cut: chain-any-0005-E06B, 319–320.
- R-shaft-same-cut: chain-any-0010-DF8D, 277–278.

Each interrupted sequence starts work after a requested NMI. Stable
actor ticks are already present at the first overrun, with the numerator
and completed count held. On the finishing cut the numerator and count
advance and no stable actor clock advances again. The intervening held
cut leaves all three observations unchanged. In each row's two
separately listed normal brightening cuts, actor and fade observations change in the same
cut. Their ordering there is supported by the existing independent
boss-ceres-ridley FadeStepsTaken decode, including bank 82 E737 and the
beacon's read of the old numerator, rather than by the final state alone.

Production inventory at 9e7268c7a3: the shaft's early turn keys on WorkStart.
The ordinary early turn keys on PassageWork::Ready. In the played verifier
for these ordinary windows, outside the return-darkening exception and
contents fetch, Ready follows publication. Thus the current adapter can
move an ordinary actor turn from an interrupted start to its finishing
cut. Existing replay masks need the actors' stable clock observation at
these cuts before that correction can be accepted.

Integration should preserve work-start random and fade acknowledgment as
separate facts. Compare the clock field along with the fade and completion
fields throughout each window. An actor-at-fade-step mutant should fail
the first interrupted start and a repeated-actor mutant should fail its
finishing cut. A presentation-disabled check must replay the same admitted
work and acknowledgment stream.

During integration the brightening schedule must replace the ordinary
ready-driven early turn and exclude brightening from the late
door-report fallback. Otherwise a continuation with Enemies in the door
report still advances ordinary actors after the fade. Preserve that
fallback on its existing non-brightening passage turns. World doors
continues to decide fade progression from admitted PassageWork.
