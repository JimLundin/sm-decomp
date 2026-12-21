# The turning plane, decode and replay evidence

Companion to [the shared plane rule](../../game/plane.md). Observer and integrator only.

## Source and observations

Bank 8B `$8532..85CF` samples the pose after the scene update. `$8B:858F` gives
the signed scaled product. The turn samples at `$A0:B443` match the spec's truncated
sine for all 256 angles. The [flight's source notes](../screens/screens-flight.decode.md#sources)
record that check. The scene's drawing origin is independent of this routine. The scene
notes identify when its origin and art are installed.

| Quantity | WRAM mapping |
| --- | --- |
| Angle and zoom | `198D` low byte and `198F` |
| Scroll input | x `1993.1991`, y `1997.1995`, in signed whole and unsigned fractional parts |
| Matrix output | signed words `0078, 007A, 007C, 007E`, in that order |
| Scroll output | signed words `00B1, 00B3` |
| Origin | `0080, 0082`, compared with scene content outside the transform |

The recorded vectors sample these settled cuts.

| Vector | Row and cut |
| --- | --- |
| R-ceres-setup | `any-fly-to-ceres`, 32 |
| R-ceres-rush | `any-fly-to-ceres`, 85 |
| R-station-break, R-station-turn | `chain-any-0011-DF45`, 733, 734 |
| R-zebes-approach, R-zebes-bank, R-zebes-clear | `chain-any-0011-DF45`, 1,431, 1,716, 2,123 |

## Focused reference comparison

The observer reference evaluates the spec independently using the recorded pose on each
settled cut. It compares all four matrix values and both scroll coordinates. The held output
baseline repeats each scene's first settled output. The reference derives the output from
the pose and the per-scene replay separately verifies where that pose came from.

| Scene | Settled cuts | Reference | Held first output |
| --- | --- | ---: | ---: |
| Flight to Ceres | `any-fly-to-ceres`, 32 through 802, including 28 lag cuts | 771/771 | 52/771 |
| Station explosion | `chain-any-0011-DF45`, 283 through 1,004, including 27 lag cuts | 722/722 | 66/722 |
| Flight to Zebes | `chain-any-0011-DF45`, 1,014 through 2,123, all finished | 1,110/1,110 | 32/1,110 |

Setup masks remain in the per-scene notes. T1 and E2 own partial transfer and setup cuts.
The picture, graphics and palette bytes, intermediate effect writes and sprite table belong
to the scene's drawing and effect witnesses. The plane reference compares the settled
matrix and scroll even when a settled cut selects another view.

For an adoption, keep the scene's vector file byte-identical and retain the reviewed
indexed outcome, observation digest and counts. Compare the matrix and scroll after the
scene update. A swapped off-diagonal entry on a non-square pose or an off-by-one scroll in
the game's encoder or the played verifier must fail the migrated path's indexed comparison.

- Zebes uses the `chain-any-0011-DF45` receipts for the flight and receiving load, including
  colour-effects/flight-to-zebes and departure/dispatch-to-load.
- Ceres flight uses both `any-fly-to-ceres` receipts and the flight in `any-power-on`.
- Explosion uses the `chain-any-0011-DF45` receipts for the explosion and following flight,
  including explosion/dark-light-and-draws.

The constructed zoom vectors check the signed shifts from 0 by −1 and from 32,767 by +1.
Checked entry and restore accept 32,767 and reject 32,768. The recorded cut comparison
above exercises the transform at settled in-range zooms.
