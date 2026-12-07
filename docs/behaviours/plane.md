# The turning plane

A gunship or station picture turns, changes size and moves across a scene on a plane.

## Header

Mechanisms: render::plane

The caller supplies a plane pose. [The flight to Zebes](screens-zebes.md), [the flight to
Ceres](screens-flight.md) and [the station explosion](screens-explosion.md) own changes to that
pose and decide when to publish the result. The shared rule has no State, frame clock or scene
content. It replaces the two scene transforms and the explosion's conversion in
`game::production::played::explosion`.

The renderer receives a matrix and whole-pixel scroll as one value. A drawing's origin and art
come from its scene content and can change with the active picture pack. Changing that content
leaves the rule and the pose unchanged.

## Values

| Quantity | Type and units | Read by |
| --- | --- | --- |
| Angle | `PlaneAngle`, byte in 256ths of a clockwise turn | `PlaneTransforms`, pose motion |
| Zoom | `PlaneZoom`, 0 through 32,767 in 256ths. 256 shows the picture at its size and a higher value shows it smaller | `PlaneTransforms`, pose motion |
| Scroll | `Pair<Fixed>`, signed x and y in 65,536ths of a pixel, rightward and downward | `PlaneTransforms`, pose motion |
| Pose | `PlanePose`, the angle, zoom and scroll | `PlaneTransforms`, the scene that moves it |
| Matrix | `PlaneMatrix`, four signed values `(a, b, c, d)` in 256ths, in row order | renderer |
| Transform | `PlaneTransform`, the matrix and whole-pixel scroll (`Pair<i16>`) | scene publication, renderer |

Every angle byte is valid. An angle changed by a signed count wraps modulo 256. A pose
at given whole pixels starts with fractions zero. The cleared pose has zero angle, zoom and scroll.
Scroll sums wrap with
the shared signed 16.16 position, and each whole pixel is the floor of its axis.

## Zoom

### PlaneZoomStaysInRange

- kind: mechanic.
- summary: the plane's zoom stays in the supported range as the scene changes it or restores it.
- params: zoom in 256ths, 0 through 32,767 inclusive. A shift is a signed count in the same units.
- switch: Fixed.
- A shift → add the signed count to the current zoom. If the result is below 0, keep 0.
  If it is above 32,767, keep 32,767. Otherwise keep the sum [C-zoom-min-minus-one,
  C-zoom-max-plus-one, C-zoom-shifts-within-range].
- Checked entry or restore of a zoom within the inclusive range → accept that zoom
  [C-zoom-restore-maximum].
- Checked entry or restore of a zoom above 32,767 → refuse it [C-zoom-restore-out-of-range].
- checked: constructed.

## Transform

### PlaneTransforms

- kind: mechanic.
- summary: the pose gives the scale and turn of the picture and where it stands.
- params: angle `t`, zoom `z` and scroll `(x, y)` from the pose. Let
  `S(t) = trunc(256 × sin(2π × (t mod 256) / 256))`. Truncate toward zero.
  `S(0), S(64), S(128), S(192)` are exactly `0, 256, 0, −256` respectively.
- switch: Fixed.
- Any pose → `a = d = floor(S(t + 64) × z / 256)` and `b = floor(S(t) × z / 256)`.
  Set `c = −b` after rounding `b`. Every entry fits in −32,767 through 32,767.
  [R-ceres-setup, R-ceres-rush, R-station-break, R-station-turn, R-zebes-approach, R-zebes-bank,
  C-small-positive, C-small-negative, C-second-quadrant, C-third-quadrant, C-square-maximum,
  C-quarter-maximum, C-half-maximum, C-three-quarters-maximum]
- Any pose → scroll to `(floor(x), floor(y))` in whole pixels. For example a position of
  −1/65,536 px scrolls to −1 px. The scroll still reports when the zoom is zero.
  [R-ceres-rush, R-station-turn, R-zebes-bank, C-square-maximum, C-quarter-maximum,
  C-half-maximum, C-zero-zoom]
- Cleared pose → all four matrix entries and both scroll coordinates are zero. [R-zebes-clear]
- checked: oracle; constructed.

## Source references

- [clean/render/src/plane.rs](../../crates/clean/render/src/plane.rs)
  - `PlaneTransforms` (`PlaneAngle::sine`, `PlaneAngle::cosine`, `PlanePose::whole_pixels`,
    `PlaneTransform`, `transform`)
  - `PlaneZoomStaysInRange` (`PlaneZoom::new`, `PlaneZoom::shifted`)
