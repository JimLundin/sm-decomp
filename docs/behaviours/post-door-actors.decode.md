# After-door actor evidence

Private observer material. Keep this outside the confined export.

The existing World Doors decode section “Ceres return, ready fade work
before a finished frame” identifies the ready-before-publication cuts and
the ordering inside bank 82 E2DB. The interpolation passes before actor
work starting at E2E0. For every recorded window compare 0998 and 099C
(door phase), C400 (shade numerator), 05B6 (completed frame count), and
stable nonempty enemy slots' per-instance frame counts (ID 0F78, clock
0FA4, stride 64 bytes). A step counts on a stable slot only if its clock
advances by one modulo 65536. These are observations of the selected
populations, not a substitute for the report's authority.

- R-return-ready-held uses chain-any-0006-E0B5 cuts 1615–1634.
  At 1617, 1621, 1625, 1629 and 1633 the shade and four stable clocks
  advance before a finished frame. At each following cut the completed
  count advances and those clocks hold.
- R-ordinary-darkening uses chain-any-0003-DFD7 cuts 185–189. Actor and
  shade changes on 186 and 189 coincide with completion. Interrupted
  work before those cuts changes neither.
- R-darkening-ends uses chain-any-0003-DFD7 cuts 223–224. The first
  cut advances two clocks with shade. The last prepares the shade's
  final change, completes and advances no clock.

Shaft row chain-any-0010-DF8D cuts 153–154 splits one native actor
clock before publication and seven after. This round does not model
that partial population visit. The existing typed report-driven
permission and unsupported boundaries are retained. Coordinate future
population handling with the #1478 owner.

At production base 394e2cfb18 the target is State::pass: passage_export
prepares the exported palette, then game tests not-brightening and
Activity::Enemies in the late fallback of the early actor match. Move
that predicate, leaving Enemies::none, actor model execution and actual
door work in their owners. The earlier brightening turn remains on
the separate Play schedule. Retain stored work readiness and semantic
picture acknowledgment as independent inputs.

Integration acceptance should run an observed return-darkening window
through the live adapter with an actor-role comparison. Retain the
Rooms-level 24-cut palette, shade, counter and publication witness.
A planted publication-gated actor opportunity should omit the ready
held visit; a repeated opportunity should be detected on its subsequent
acknowledgment. Check the final darkening stop and brightening exclusion.
