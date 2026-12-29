<p align="center">
  <img alt="Pomar" src="branding/logo/logo-horizontal.svg" width="320">
</p>

<p align="center"><b>The free dock for Windows 11.</b></p>

<p align="center">Apache-2.0 · Windows 11 · Rust · release candidate 0.0.1-rc.1</p>

<p align="center"><a href="README.md">Português</a> · English</p>

## What it is

Pomar is a free, open source **app dock for Windows 11**: a glass shelf at the bottom of the screen whose icons grow under the cursor, with running-app indicators and click-to-open or click-to-focus. It is written in Rust, runs as ordinary processes with no service or driver (up to three `pomar.exe`: the main one, a helper for the global keyboard shortcut, and a watchdog that restores the Windows taskbar if the main one hangs or is killed), and **injects nothing into Explorer**: it only uses public Windows APIs.

<p align="center">
  <img alt="The Pomar dock with the cursor over Terminal" src="docs/img/scene-dune.png" width="720">
</p>

> **Release candidate 0.0.1-rc.1 (pre-release).** It works and has its own installer, but this version is still being tested and may have bugs. See [Known limitations](#known-limitations) and the [CHANGELOG](CHANGELOG.md#english). Releases are published as pre-releases on the [Releases](../../releases) page.

## What works today

- **Dock:** floating glass pill (edge refraction, specular highlight, soft shadow, light/dark adaptation) at the bottom, left or right; spring magnification where neighbours move apart; a grip line to resize icons by dragging (right-click for auto-hide, magnification and position); own icons for a few default apps
- **Menu bar:** soft translucent veil with adjustable height and opacity, focused app, Window menu, clock and status items
- **Control Center:** Wi-Fi, Bluetooth, airplane mode, Do Not Disturb, dark mode, brightness and volume
- **System:** no taskbar button (tray icon only), hides and restores the Windows taskbar, glass Settings window that applies live, own installer
- Pinned apps from a shortcuts folder and/or `config.json`, running indicator, click to open or focus, work-area reservation or auto-hide, automatic config reload

Planned: multiple monitors, a window overview and a cheaper background capture. See [docs/roadmap.md](docs/roadmap.md) (Portuguese).

## Install

**Requirements:** Windows 11 (tested on build 26300), 64-bit, with the WebView2 Runtime (built in). No administrator rights needed. Windows 10 is not validated.

Download `pomar-setup-<version>.exe` from [Releases](../../releases) and run it. It is Pomar's own installer (Rust + WebView2), per-user (`%LOCALAPPDATA%\Programs\Pomar`), no admin rights. Silent mode: `pomar-setup.exe /S [/D=<dir>] [/DESKTOP] [/NOSTARTUP] [/KEEPTASKBAR] [/LAUNCH]`. Uninstall from Installed apps or `uninstall.exe /S`. A portable zip and `SHA256SUMS.txt` are attached to each release.

Pomar has no taskbar button, only a tray icon. By default it hides the Windows taskbar while running and restores it on exit, on crash and at the next start (`pomar.exe --restore-taskbar` to do it by hand; `--keep-taskbar` or the Settings option to keep it).

To uninstall, use Installed apps, or run `uninstall.exe` from the install folder (`/S` for silent, with an exit code that reflects the real result; `/REMOVESETTINGS` to also delete `config.json` and its copies in `%APPDATA%\Pomar`, keeping the `Pinned` folder). The uninstaller asks Pomar to quit and waits for the Windows taskbar restoration; if Pomar does not close it stops without removing anything. The installer only writes to an empty folder or a previous Pomar install. The installer and the executable are not code-signed, so SmartScreen may warn.

## Known limitations

- Primary monitor only (bar and dock); multiple monitors and `explorer.exe` restarts were not tested.
- Tested at 100%, 125% and 150% display scale, on Windows 11 only.
- When pressing the Windows key in quick bursts, SearchHost focus flashes briefly in about 3.2% of measured bursts; the dock was missing in about 0.4% of test captures.
- Behavior with the lock screen was not validated.
- The glass background comes from a screen capture (3 fps idle, 30 fps animating): DRM-protected video renders black.
- The transparent area above the dock captures mouse clicks.
- Installer and executable are unsigned.
- Restoring the Windows taskbar and desktop icons is best effort. If every Pomar process is killed or the PC loses power, the taskbar can stay hidden until Pomar runs again (or `pomar.exe --restore-taskbar`). Repairing a leftover work-area reservation uses `SPI_SETWORKAREA` and can temporarily overlap another app bar; set `"dock": { "reserve_work_area": false }` to avoid reserving space.
- If restoring the desktop icons fails five times, Pomar keeps `%LOCALAPPDATA%\Pomar\desktop-icons.json`, does not retry at startup and does not capture a new layout. Leave the file in place and, with Pomar closed, run `pomar.exe --restore-taskbar` first (it retries the saved copy without the startup limit). If you keep a copy elsewhere, `pomar.exe --restore-icons <file>` accepts the `desktop-icons.json` file as is.
- Uninstalling is refused while another copy of Pomar (for example the portable one) is running, and installing to a different folder is refused while an install is registered: uninstall first or choose the same folder. The uninstaller's exit code reflects removing files, shortcuts and data; deleting `uninstall.exe` itself and its Apps entry happens right after it exits and is retried from that entry if it fails.

## Privacy and intercepted keys

Pomar has no telemetry, update checker or network traffic of its own; the launcher web search only opens your browser when you pick that result.

- **Keyboard.** A helper process (`pomar.exe --key-helper`) installs a global keyboard hook to open the launcher. The hook sees all keys but only acts on the Windows key alone, `Win+S`, `Win+Q`, `Ctrl+Esc` (these open Pomar's launcher instead of Start or Windows Search) and the configured hotkey (default `Alt+Space`). Typed text is never stored or sent. Give the keys back to Windows with `"launcher": { "take_over_win_key": false }`; turn the launcher off with `"launcher": { "enabled": false }`.
- **Files created:** `%APPDATA%\Pomar\config.json` (and `.bak`); under `%LOCALAPPDATA%\Pomar`: `launcher-usage.json` (launcher history, **on by default**, includes paths of items you opened), `winsearch.ps1`, recovery copies (`taskbar-state.json`, `work-guard.json`, `desktop-icons.json` with desktop icon names and positions), `airplane.json`, `pomar.log` and the `WebView2` cache.
- **Launcher history:** run "Clear Launcher History" in the launcher or delete `launcher-usage.json`; set `"launcher": { "remember_history": false }` to stop recording (old history then no longer affects result ranking, but the file stays until you delete it).
- **System changes that persist after Pomar exits:** Control Center actions (Wi-Fi, Bluetooth, dark/light theme, volume, brightness, notifications) change Windows settings on purpose and are not undone.
- **Recovery is best effort:** the taskbar and desktop icons are restored on exit, by the watchdog and at the next start; if every Pomar process is killed or the PC loses power, the taskbar can stay hidden until Pomar runs again (or `pomar.exe --restore-taskbar`).

## Build and run

Requirements: Windows 11 (WebView2 Runtime is built in), stable Rust 1.92+ with the MSVC toolchain and Visual Studio Build Tools (C++).

```powershell
cargo build --release
.\target\release\pomar.exe
.\target\release\pomar.exe --config C:\path\to\config.json
```

On first run `%APPDATA%\Pomar\config.json` is created. The config keys are listed in the [Portuguese README](README.md#configuração).

### Shortcuts with `make`

GNU make. On Windows install it with `winget install ezwinports.make` plus Git for Windows; it works from PowerShell, cmd and Git Bash; without `make`, use the `cargo` commands above.

| Command | What it does |
|---|---|
| `make` or `make help` | Lists the commands |
| `make dev` | Windows: runs a release build with the test config `C:/pomar-teste/config.json` and `--keep-taskbar`. On macOS it says the app is Windows-only and runs `make check` |
| `make check` | macOS: `tools/mac/check.sh`. Windows: `cargo fmt --check`, `clippy -D warnings`, `cargo test` and the Node tests |
| `make build` | Windows: `cargo build --release --locked -p pomar` |
| `make test-config` | Creates `C:/pomar-teste/config.json` only if missing |
| `make try PR=<n>` | Windows: downloads `pomar-<sha>.exe` from the latest green CI run of the PR (needs `gh`), verifies its SHA256 against the log of the `check` job of the same run (fails on zero or several hash lines), and only then runs it with the test config. Only PRs whose branch lives in `FernandoHaeser/pomar` are accepted |
| `make restore` | Windows: `pomar.exe --restore-taskbar` |
| `make clean-test` | Deletes only `C:/pomar-teste`, a path fixed in the script (asks first) |

These commands never touch `%APPDATA%\Pomar\config.json`. `make` finds the Git for Windows `sh.exe` by itself (default folders, or derived from `git.exe`), so `sh` does not need to be on PATH. If it is not found, it stops with a message to install Git for Windows. An unknown target prints the command list.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) (both in Portuguese). Issues and pull requests in English are welcome.

## License and trademarks

[Apache-2.0](LICENSE). Pomar is independent and **not affiliated with, sponsored by or endorsed by** Apple Inc., Microsoft Corporation or Yadokari. All trademarks belong to their owners. The "Pomar" name and logo are not licensed for use as a trademark; forks should rename and rebrand (see [branding/brand.md](branding/brand.md)).


