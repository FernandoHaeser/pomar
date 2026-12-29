# Dock and bar animation timings vs Pomar (F1-T4)

A report, not a CI gate. Numbers only: no capture or video of macOS is stored (the recordings were analysed in a temporary folder and deleted). Tools: `tools/mac/dock-timing.mjs`, `tools/mac/dock-timing-events.swift`. Instrument limits: `method.md`.

## What was and was not measured

| Item | Status |
| --- | --- |
| Dock reveal and hide (delay and duration) | measured, 5 runs |
| Menu bar reveal and hide (duration) | measured, 5 runs; delay not measured |
| App launch bounce | **not measured**: manual script below |
| Minimize effect | **not measured**: manual script below |

Why the last two are manual: the host terminal runs in a full-screen Space, so the Dock only appears when the pointer pushes the screen edge, and windows of other apps open in other Spaces that the recording cannot see. A launch with `open -g` from a script was recorded 5 times. In the one recording inspected frame by frame the new Dock tile produced 3 frames of change (0.3 grey levels against a noise of 0.09) and nothing else until the app was quit; the other four gave 2 to 3 isolated bursts each, with no repeated movement. There was no bounce to time that way. The bounce comes from a launch the user starts (a click on the Dock), and a minimize needs a window in the visible Space.

## Setup

| Item | Value |
| --- | --- |
| macOS | 26.6.2 (25G83) |
| Display | 1512x982 pt at 2x, up to 120 Hz |
| Dock preferences | untouched: `autohide` 0, `autohide-delay`, `autohide-time-modifier`, `mineffect`, `launchanim` absent (factory), `tilesize` 46 |
| Situation | full-screen Space, where macOS hides and reveals the Dock and the menu bar by pointer push; no preference was changed for this report |
| Pointer | scripted `mouseMoved` events with deltas pushing 6 px per 10 ms into the edge for 3 s, then a jump 120 pt away from the edge |

## Instruments and resolution

- **Accessibility position (Dock only).** A thread reads the top of the first Dock tile in a loop while the pointer events are posted, timestamping each read with the same wall clock as the pointer events. The position changes at most every **9.3 ms** (median step between changed values, all runs), which is therefore the resolution of every AX number. Delays are measured from the moment the pointer event is posted, so they include the event delivery latency (not separated).
- **Video.** `screencapture -v` of the bottom (or top) 140 pt, analysed frame by frame: a region diff against the first frame; onset is the first frame above 5% of the plateau, settled the first frame at 95% or more. The frame rate is nominal 60 fps (16.7 ms) but frames only exist when the screen changes; the largest frame gap around the measured edges was 17 to 25 ms for the Dock and 17 to 33 ms for the menu bar. **Resolution is 1 frame, 17 to 33 ms**, so each video duration is uncertain by about one frame at each end. The video cannot give delays here: it does not capture the pointer, so it has no mark for the instant the pointer reached the edge.
- Spread is the minimum and maximum of 5 runs; the median is the middle run.

## Mac numbers (5 runs each)

| Event | Method | Median | Min to max | Resolution |
| --- | --- | --- | --- | --- |
| Dock reveal delay (pointer at edge to first movement) | AX | 183 ms | 178 to 183 | 9.3 ms |
| Dock reveal duration, first movement to resting position | AX | 213 ms | 213 to 215 | 9.3 ms |
| Dock reveal duration, 5% to 95% of the travel | AX | 176 ms | 175 to 177 | 9.3 ms |
| Dock reveal duration, 5% to 95% of the pixel change | video | 125 ms | 117 to 133 | 1 frame (17 to 25 ms gaps) |
| Dock hide delay (pointer leaves to first movement) | AX | 20 ms | 19 to 20 | 9.3 ms |
| Dock hide duration, first movement to hidden | AX | 214 ms | 212 to 214 | 9.3 ms |
| Dock hide duration, 5% to 95% of the travel | AX | 177 ms | 175 to 177 | 9.3 ms |
| Dock hide duration, 5% to 95% of the pixel change | video | 125 ms | 117 to 133 | 1 frame |
| Menu bar reveal duration, 5% to 95% of the pixel change | video | 133 ms | 133 to 150 | 1 frame (17 to 33 ms gaps) |
| Menu bar hide duration, 5% to 95% of the pixel change | video | 125 ms | 117 to 133 | 1 frame |
| Menu bar reveal and hide delay | not measured | | | |
| App launch bounce | not measured | | | |
| Minimize effect | not measured | | | |

Notes:

- The Dock travels 70 pt (top of the first tile from 982 pt to 912 pt) and slows down at the end: the first and last 5% of the travel together take about 37 ms, which is why "first movement to resting position" (213 ms) is longer than "5% to 95%" (176 ms). The pixel-based video figure (125 ms) is shorter again because the region diff saturates before the motion stops; do not compare video and AX rows with each other.
- The delay of 183 ms is the Dock's reveal in a **full-screen Space**. The `autohide-delay` key is absent on this Mac. Whether the delay is the same on a normal desktop with Auto-hide on was not measured.
- The "bar appear time" in the plan is read here as the macOS menu bar sliding in in a full-screen Space; Pomar's bar is a different thing (its own top bar, with its own auto-hide), so the comparison is a reference, not a like-for-like.
- All runs were taken back to back in one session; no run was discarded.

## Pomar equivalents

Read from `src/autohide.rs`, `src/config_schema.rs`, `ui/dock.css` and `ui/dock.js`; nothing measured on Windows (that is G-Win, below).

| Event | Pomar value | Setting | Mac reference | Difference |
| --- | --- | --- | --- | --- |
| Dock reveal delay | `dock.auto_hide_delay_ms`, default 150 ms, clamped 0 to 2000 | yes (`auto_hide_delay_ms`) | 183 ms | setting 180 would match |
| Bar reveal delay | `bar.auto_hide_delay_ms`, default 150 ms, clamped 0 to 2000 | yes | not measured | |
| Hide delay (dock and bar) | 500 ms constant (`HIDE_DELAY`) | **no** | 20 ms | Pomar waits 480 ms longer |
| Reveal and hide duration (dock and bar) | 360 ms constant (`ANIMATION_MS`), ease `1 - 2^(-10 t)`; 5% to 95% of the travel is about 153 ms by calculation | **no** | 213 ms first movement to rest; 176 ms 5% to 95% | Pomar is 147 ms longer to the end, but similar over the middle 90% |
| Launch bounce | CSS `launch`, 0.72 s, 2 iterations (1.44 s total), only when the app is not running | on/off only (`dock.launch_animation`, default true); no duration setting | not measured | |
| Minimize effect | none drawn by Pomar; the Settings switch `minimize_animation` toggles the Windows system animation (`SPI_SETANIMATION`) | on/off (Windows setting) | not measured | |
| Icon slot enter and rearrange | 0.26 s enter, 240 ms rearrange, 200 ms settle (`REARRANGE_MS`, `SETTLE_MS`, `slot-enter`) | no | not measured | |

What the table says: the reveal delay already has a setting that can match the Mac; the hide delay and both durations do not have settings and differ from the Mac. Adding settings (`auto_hide_hide_delay_ms`, `auto_hide_duration_ms`) would be a code change, not done here. Whether to adopt any value is the owner's decision.

## G-Win: measuring Pomar on Windows (owner)

Run `scripts/frame-sequence.ps1` on Pomar with auto-hide on, record the frame at which the cursor reaches the edge, the first frame with movement and the first frame at rest, and write the three times next to the Mac figures above. Compare the delay with `dock.auto_hide_delay_ms` and the 360 ms constant. The tool above is macOS-only.

## Manual recording script for the owner (bounce, minimize, menu bar delay)

Setup: a normal desktop Space (not full screen), Dock visible. Nothing here changes any preference.

1. Open Screenshot (`Shift+Cmd+5`), choose "Record Selected Portion", select the strip of the Dock and the area above it (about 150 pt tall), tick "Show Mouse Clicks" so the click is visible in the video. Start recording.
2. **Launch bounce:** click an app tile that is not running, wait until the bounce stops, quit the app. Three times, with a pause of 3 s between.
3. **Minimize:** open a plain app window, press `Cmd+M`, wait 2 s, click the minimized tile to restore. Three times. Note the minimize effect (Genie or Scale) in System Settings, Desktop & Dock.
4. **Menu bar delay (optional):** with "Automatically hide and show the menu bar" on, move the pointer from the middle of the screen to the top edge and hold it there for 2 s, then back, three times. The recording shows the pointer, so the frame where it touches the edge marks the start.
5. Stop the recording and give the three files to the worker. Do not commit them: the worker reads the frame timestamps (`ffprobe -show_entries frame=pts_time`), writes the table of frame numbers and times, and deletes the videos.

What gets written per event: last frame before the event, first frame after, and time difference (the uncertainty is that difference), for each of the 3 runs, then median and min to max.
