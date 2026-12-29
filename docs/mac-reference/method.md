# Measuring the Mac Dock: permissions and instrument spike (F1-T2)

This is a report, not a CI gate. Nothing here runs in CI and no result may become a fidelity threshold. Only numbers and method are recorded; no capture or video of macOS is stored in the repository.

## Verdict

**Automatic method viable, with two limits that must be stated with every number:**

1. The Accessibility rectangles (AX) follow the rendered magnification, but they are not equal to it. Rendered icon growth was about 0.90 of the AX growth in the measured range. Use AX for geometry and positions, and a pixel measurement for anything that claims to describe what is drawn.
2. Timing from screen recordings has no established precision yet. The best frame interval seen was 16.7 ms, but frames are variable (gaps up to 225 ms). Each event must be bracketed by its own before and after frame timestamps (see below).

## Environment

| Item | Value |
| --- | --- |
| macOS | 26.6.2 (25G83) |
| Display | 3024x1964 px, 2x, 1512x982 pt, up to 120 Hz |
| Dock | `tilesize` 46, bottom, magnification temporarily on with `largesize` 90 during the sweep |
| Host process | Orca terminal session, running full screen (the Dock was hidden by the full-screen Space and revealed by pointer push, see below) |
| Capture window (UTC, 2026-12-29) | magnification enabled 15:51:40, sweep 15:54:24 to 15:54:55, restored 15:55:23 |

The magnification and `largesize` keys did not exist before the spike. They were written with `defaults write`, the Dock was restarted, and afterwards both keys were deleted and the Dock restarted again. The final state was checked: both keys absent, `tilesize` still 46.

## Permissions

All permissions were already granted to the host process; no macOS prompt appeared and nothing was asked of the owner.

| Check | Result | Evidence |
| --- | --- | --- |
| Accessibility trusted | yes | `AXIsProcessTrusted()` returned true |
| Screen recording | yes | `CGPreflightScreenCaptureAccess()` true; `screencapture` produced images and video |
| Posting input events | yes | `CGPreflightPostEventAccess()` true; pointer moved |
| Refresh rate | 120 Hz maximum | `NSScreen.maximumFramesPerSecond` = 120 |

## Instrument checks

| # | Check | Result | Evidence |
| --- | --- | --- | --- |
| 1 | Read position and size of Dock tiles via Accessibility | yes | The Dock exposes one `AXList` whose children give `AXPosition` and `AXSize` for every tile. At rest each icon tile was 48x60 pt and separators 21x60 pt. |
| 2 | Move the pointer by script over the Dock | yes, with a condition | A plain warp (`CGWarpMouseCursorPosition`) or a move without deltas does not reveal a Dock hidden by a full-screen Space. A stream of `mouseMoved` events from `.hidSystemState` with `mouseEventDeltaY` set, pushing into the bottom edge, does. After that, moves along the Dock with deltas make it magnify. |
| 3 | Record the Dock region as video | yes | `screencapture -v -V 2 -R<region>` wrote an H.264 file of the region at 2x pixels. Frame timestamps are variable; the smallest step between frames was 16.7 ms, the largest 225 ms (static screen, no new frame). |
| 4 | Refresh rate noted | 120 Hz panel; video frames 16.7 ms apart at best | Container reports 120 fps, but consecutive frames were 16.7 ms apart at best in one short recording, with variable gaps up to 225 ms. This is a best case, not a resolution or an uncertainty. |
| 5 | Verdict | automatic, with limits above | |

## Is the instrument sensitive to the rendered magnification?

The risk raised by the reviewer: AX rectangles could be reported by the Dock process without following what is drawn. So the test compares AX against the pixels actually on screen.

Method:

1. With the Dock hidden, capture the bottom region once (baseline).
2. Reveal the Dock, move the pointer to a known x in steps of 40 pt, wait 0.9 s for the spring to settle.
3. Read all tile rectangles through Accessibility, then capture the same region. Timestamps were logged for each reading: the AX read took 1.8 to 33.8 ms, the capture process was started immediately after it (the two clock readings coincide), and the capture process ran for 70.1 to 142.2 ms. The pixels were therefore grabbed somewhere between 0 and 142 ms after the AX read ended, so the AX values and the pixels are not simultaneous. From the start of the AX read to the end of the capture the span was 72.4 to 172.1 ms (28 readings). This is acceptable only because the Dock was at rest; it says nothing about a moving Dock.
4. For each tile that is not under the pointer (the hover label would contaminate the column), take the centre column of the tile and scan upward from the tile bottom through the pixels that differ from the baseline by more than 28 levels in any channel. The highest such row is the rendered icon top. A gap of up to 20 pt ends the scan.
5. Compare rendered top with AX top.

Data: 25 pointer positions from x = 280 to 1240 pt plus three repeats at x = 760 pt; 94 tile readings with a valid rendered top before filtering, 81 after.

Exclusions, chosen after the raw fit showed outliers (so the raw column is kept next to the filtered one):

- Two separator tiles (21 pt wide at rest): not icons.
- One icon whose artwork is almost black. On the dark background its difference from the baseline is below the threshold, so the pixel detector fails on it (offset 43 to 47 pt instead of about 20). This is a limit of the pixel detector, not of Accessibility.

| Statistic | Raw (94) | Filtered (81) |
| --- | --- | --- |
| Pearson r, rendered top vs AX top | 0.66 | 0.998 |
| Slope (pt rendered per pt AX) | 0.76 | 0.90 |
| RMSE of the linear fit | 8.9 pt | 0.59 pt |
| Largest residual | 32.8 pt | 2.2 pt |
| Offset rendered top minus AX top | 17 to 58.5 pt | 17 to 22 pt (mean 19.4) |
| Control: 1000 shuffles of AX tops, 99th percentile of the absolute r | 0.26 (max 0.38) | 0.27 (max 0.39) |

Reading:

- The rendered top moves with the AX top (r 0.998 against at most 0.39 under shuffling), over AX tops from 869 to 904 pt. The instrument responds to what is drawn, not only to rectangles.
- The AX rectangle is larger than the visible icon (offset about 19 pt at the top; at rest the visible glass icon is smaller than the 48 pt tile). The slope of 0.90 means that growth of the visible icon is about 90% of the growth of the AX rectangle in this range. Any scale taken straight from AX must be reported as an AX scale, or corrected with this factor after it is measured again on a second tile size.
- The pixel detector is blind to icons that match the background. The F1-T3 sweep must pick a background where the detector works, or exclude dark icons explicitly.
- Repeats at the same pointer x gave identical AX tops and identical rendered tops (spread 0 pt over three runs). Variation between positions is therefore not noise at the 1 pt level; the residual of 0.59 pt is about one 2x pixel pair.

## Timestamps and uncertainty

| Quantity | Value |
| --- | --- |
| Settle wait between pointer move and measurement | 0.900 to 0.905 s |
| AX read duration (start to end) | 1.8 to 33.8 ms |
| AX read end to capture process start | 0 ms (same clock reading) |
| Capture process duration; the moment the pixels were grabbed inside it is unknown | 70.1 to 142.2 ms |
| Span from AX read start to capture process end | 72.4 to 172.1 ms |
| Video frame interval, best case seen in one 2 s test recording | 16.7 ms; the largest gap was 225 ms on a static screen. Not an uncertainty bound |
| Spatial resolution of images | 0.5 pt (2x pixels) |
| AX values | integer points |
| Pointer positioning | integer points; the mapping from pointer to peak tile was not measured separately |

The settle time of 0.9 s is longer than the spring needs, so measurements are at rest. They say nothing about the transient. Timing the transient (F1-T4) needs the video path. No timing precision is claimed here: the shortest frame interval seen (16.7 ms) is only the best case, and frame times are variable. For each timed event, F1-T4 must record the timestamps of the last frame before and the first frame after the event, take half of that bracket as the uncertainty, and check for dropped or repeated frames before accepting a run.

## Limits found

- Pointer reveal needs delta-carrying events (see check 2). A script that only sets the cursor position will report "no Dock" in a full-screen Space.
- With the Dock hidden, AX still lists the tiles, but at y = 982 (outside the 982 pt screen). Reading AX alone does not tell whether the Dock is visible.
- With magnification on and the pointer on the Dock, the Dock list grows wider (770 pt to 988 pt in the sweep) and tile counts can change as the Dock redraws, so tile indices must be matched by position at each reading, not by index across readings.
- The hovered tile shows a text label above the icon; the label overlaps the AX rectangle, so top-edge detection must skip that tile.
- Measurements change the owner's Dock preferences temporarily. A reusable script must restore them even on failure.

## What this does not establish

- The shape of the magnification curve. This spike has about 80 points and no fitted function; that belongs to F1-T3.
- Any animation timing (F1-T4).
- The result for other tile sizes, other display scales, or other macOS versions.

## Plan impact

The plan's R3 and R4 move from "not verified" to "verified with limits". F1-T3 can proceed with this method, provided it reports AX scale and rendered scale separately and keeps the result as a report.

## Related reports

- `magnification.md` and `magnification.csv`: the magnification curve measured with this method (F1-T3).
- `timings.md`: reveal and hide timings, with the instrument resolution stated per row (F1-T4). It adds a second instrument to the video one: a Dock tile position read through Accessibility in a loop, timestamped with the same clock as the pointer events (9.3 ms steps).
