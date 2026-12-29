# Dock magnification curve vs Pomar (F1-T3)

A report, not a CI gate. The numbers describe what this Mac did on 2026-12-29; they are not a fidelity requirement. Only numbers are stored: no capture or video of macOS is in the repository.

Data: `docs/mac-reference/magnification.csv`. Test: `tests/mac-magnification.test.mjs`. Tools: `tools/mac/measure-magnification.sh`, `tools/mac/dock-sweep.swift`, `tools/mac/magnification-grid.mjs`. Method and limits of the instruments: `method.md`.

## Result in one paragraph

On the reference Mac (`tilesize` 46, `largesize` 90) the tile under the pointer grew to 1.91 times its resting size and the effect faded out to 1.00 at about 3.5 to 3.75 tiles from the pointer. Pomar's formula (`1 + (max_scale - 1) * (1 + cos(pi * distance / radius)) / 2`, cosine fall-off) can follow that curve closely with **`max_scale` 1.94 and `magnify_radius` 273 px** (for the default `icon_size` 56 and gap 16): maximum error 0.031 of scale, inside the 0.05 tolerance. Pomar's current defaults (`max_scale` 1.5, `magnify_radius` 140) are far from it: maximum error 0.58. At `largesize` 128 the Mac peak (2.70) is above Pomar's `max_scale` limit (2.5) and a cosine of one fixed width does not fit the shape, so that setting is reported but not gated.

## Setup

| Item | Value |
| --- | --- |
| macOS | 26.6.2 (25G83) |
| Display | 1512x982 pt at 2x, up to 120 Hz |
| `tilesize` | 46 (resting tile is 48x60 pt in Accessibility) |
| `largesize` | 90 (reference) and 128 (second setting); the key is absent on this Mac, so 128 is not a confirmed factory value |
| Magnification | turned on only for the sweeps, then both keys deleted and the Dock restarted; final state read back: `largesize` and `magnification` absent, `tilesize` 46 |
| Host | full-screen Space, Dock revealed by pointer push (see `method.md`) |

## Method

1. `tools/mac/measure-magnification.sh <largesize> <out.json>` records the resting tile rectangles, enables magnification, restarts the Dock, then moves the pointer along the Dock in steps of 20 pt (44 positions from x = 330 to 1190 pt). At each position it waits 0.9 s, reads every tile rectangle through Accessibility and captures the bottom 140 pt of the screen. The preferences are restored by a trap on exit.
2. Each largesize was swept twice (88 readings). Readings whose tile count differed from the resting layout, or whose pointer fell outside every tile, were dropped: 12 of 88 for largesize 90 and 6 of 88 for largesize 128.
3. **Offset (x axis).** The magnified layout moves tiles, so the pointer is mapped back into the resting layout by interpolating inside the tile that contains it (magnified edges to resting edges). Offset = (resting centre of the tile minus mapped pointer) divided by the resting pitch (48 pt), in tiles. Negative offsets are tiles to the left of the pointer. The offset does not depend on the display scale.
4. **AX scale (y axis, primary).** Accessibility tile width divided by the resting width of the same tile.
5. **Rendered scale (secondary).** Distance from the tile bottom to the highest pixel that differs from a baseline capture, divided by the median of the same tile when it was not magnified. It needs a visible icon over the baseline, skips the tile under the pointer (its hover label contaminates the column) and is only reported for |offset| of at least 0.75 tile with at least 6 observations, so the cells around the pointer are empty.
6. The CSV grid is 33 offsets (-4 to +4 in steps of 0.25 tile). Each AX value is a local linear fit over the observations within 0.3 tile (the `samples` column counts them, 32 to 42 per row); each rendered value is the median within 0.25 tile.

## Measured curve (largesize 90)

| Offset (tiles) | 0 | 0.5 | 1.0 | 1.5 | 2.0 | 2.5 | 3.0 | 3.5 | 4.0 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| AX scale | 1.913 | 1.882 | 1.791 | 1.646 | 1.457 | 1.240 | 1.068 | 1.004 | 1.000 |

- The left and right sides agree within 0.002 of scale (checked by the test, which allows 0.02).
- The two runs agree closely; the AX curve is stable to about 0.001 between runs. A third run of largesize 90 with the committed script (not part of the CSV) matched the CSV within 0.0015 at offsets 0, 1, 2, 3 and 4.
- Peak 1.913 sits between `largesize / resting tile` (90/48 = 1.875) and `largesize / tilesize` (90/46 = 1.957), so neither ratio predicts it exactly.
- Rendered scale follows AX scale: largest difference 0.042 over the 28 cells where it exists. This is a different statement from the F1-T2 slope of 0.90, which compared the position of the icon top, not a height ratio.

## Pomar curve

Read from the source, not copied: the test extracts `falloff` and the `target` expression from `ui/dock.js` and evaluates them, and it takes `icon_size`, `max_scale`, `magnify_radius` from `src/config_schema.rs` and `FULL_GAP` from `ui/dock.js`. `distance` in Pomar is the pointer distance to the resting slot centre, so it maps to the offset above with `distance = |offset| * (icon_size + gap)` = `|offset| * 72` px at the defaults. `ui/dock.js` was not changed.

Only the steady-state scale is compared. The spring (`SPRING_STIFFNESS` 320, `SPRING_DAMPING` 24) and the way Pomar shifts neighbours (`layoutShifts`) are not part of this comparison, and neither is the Mac's own transient.

## Proposal

| Parameter | Proposed | Why |
| --- | --- | --- |
| `max_scale` | **1.94** (valid range 1.0 to 2.5) | best fit of the AX scale at largesize 90 |
| `magnify_radius` | **273 px** for `icon_size` 56 and gap 16; in general **3.79 x (icon_size + gap)** | the fade-out is 3.79 tiles wide; Pomar measures it in px, so it must follow the pitch |

Check against the data (test output, tolerance 0.05 of scale):

| Settings | Max error | Where |
| --- | --- | --- |
| Proposed 1.94 / 273 | 0.031 | 3.0 tiles |
| Best grid-search fit inside Pomar's limits | 0.032 (1.94 / 272) | |
| Current defaults 1.5 / 140 | 0.584 | 1.5 tiles |

Notes for whoever adopts it:

- `magnify_radius` is clamped to 40 to 400 px by Pomar, so with a pitch above 105 px (`icon_size` above 89) the equivalent radius (more than 400 px) cannot be set.
- The error is largest in the tail: at 3.0 tiles the cosine gives 1.096 against the measured 1.068.
- A scale of 1.94 on a 56 px icon gives a 109 px icon; Pomar's reserved space (`reach` in `ui/dock.js`) already follows `max_scale`.
- The decision to adopt the numbers belongs to the owner. The Windows comparison (G-Win: same pointer sweep on Pomar with the proposed values, owner says yes/no on resemblance) is not done here.

## Largesize 128 (reported, not gated)

| | Value |
| --- | --- |
| Measured peak (AX scale) | 2.701 |
| Best cosine fit without Pomar's limit (`max_scale` up to 2.6) | 2.60 / radius 4.0 tiles, error 0.109 |
| Best fit inside Pomar's limit (`max_scale` 2.5) | 2.50 / radius 4.0 tiles (288 px), error 0.201 |

The measured curve is narrower in the tail and flatter at the top than a cosine, so even with room above 2.5 the cosine misses by more than 0.05. The test records this (`tests/mac-magnification.test.mjs`, last two tests) and does not fail on it. Matching that setting would need a limit above 2.5 and a different fall-off function; that is a product decision, not part of this report.

## Limits

- One Mac, one display scale, one macOS version, one tile size. The curve is normalized by the resting pitch, but the shape at other tile sizes was not measured.
- AX scale is the Dock process's tile width, not pixels (see `method.md`); rendered scale is a noisy cross-check.
- The sweep waits 0.9 s per position, so only the settled state is described.
- Positions were taken along the pointer's path at one height; the vertical distance from the Dock was not varied.
- The pointer-to-resting-layout mapping is an interpolation: if the Dock maps the pointer differently inside a tile, the x axis is shifted by less than a tile.
