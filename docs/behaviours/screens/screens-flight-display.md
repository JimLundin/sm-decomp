# Display selection in the flight to Ceres

[Example vectors](../../../scenarios/vectors/screens-flight-display.toml)

The [flight to Ceres](screens-flight.md) supplies this selection on each finished
frame after its stage and sprite motion. The picture content supplies the origin
for both selections. The renderer keeps the last publication on a borrowed cut.

Mechanisms: none

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Drawing selection | `FlightView`, `GunshipPlane` or `StationTiles` | renderer |
| Origin | `Pair<i16>`, signed whole pixels | renderer |

## Drawing selection

### FlightDisplaySelectsPicture

- kind: mechanic.
- summary: the gunship turns on a plane, then the tiled station picture appears.
- params: the imported gunship drawing's origin. The shipped origin is (56, 24) px.
- switch: Fixed.
- Setup → select `GunshipPlane` under blanking. Keep the plane and sprites selected
  while waiting for music and while the gunship appears, rushes, turns and flies away.
  Samples outside the plane picture are transparent.
  [R-dark-plane-setup, R-first-visible-plane, R-gunship-turn, R-last-plane]
- The station appears → select `StationTiles`, with the station's tiled picture and
  sprites. Clear plane overflow selection on this cut. Keep this view through the
  label, fade and final blank. [R-first-station-tiles, R-final-station-blank]
- Either view → publish the imported gunship drawing origin in whole pixels, even
  while displaying the tiled station picture. [R-dark-plane-setup, R-first-station-tiles,
  R-final-station-blank, C-adjusted-origin]
- checked: oracle; constructed.
