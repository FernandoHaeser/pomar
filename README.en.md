<p align="center">
  <img alt="Pomar" src="branding/logo/logo-horizontal.svg" width="320">
</p>

<h3 align="center">The glass dock for Windows 11. Free, open and discreet.</h3>

<p align="center">
  <a href="https://github.com/FernandoHaeser/pomar/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/FernandoHaeser/pomar/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="Apache-2.0 license" src="https://img.shields.io/github/license/FernandoHaeser/pomar"></a>
  <a href="https://github.com/FernandoHaeser/pomar/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/FernandoHaeser/pomar?include_prereleases&label=release"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078d4">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.92%2B-b7410e">
</p>

<p align="center">
  <a href="#what-it-is">What it is</a> ·
  <a href="#features">Features</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#install">Install</a> ·
  <a href="#configuration">Configuration</a> ·
  <a href="#contributing">Contributing</a> ·
  <a href="README.md">Português</a>
</p>

<p align="center">
  <img alt="Pomar on a light wallpaper: glass menu bar on top and the dock at the bottom" src="docs/img/scene-dune.png" width="90%">
  <br>
  <sub>Real capture of the app on Windows 11. Pomar does not change your wallpaper: the backgrounds in these images are test images.</sub>
</p>

## What it is

Pomar is a free, open source **app dock for Windows 11** in liquid glass: a glass shelf at the bottom whose icons grow under the cursor, a **menu bar** on top and a **Control Center** for quick system toggles. It is written in Rust.

It runs as ordinary processes with no service, driver, administrator rights or DLL injected into Explorer: it only uses public Windows APIs. Up to three `pomar.exe` processes appear: the main one, a helper for the global keyboard shortcut, and a watchdog that restores the Windows taskbar if the main one hangs or is killed.

> **Release candidate 0.0.1-rc.1 (pre-release).** It works and has its own installer, but this version is still being tested and may have bugs. See [Known limitations](#known-limitations) and the [CHANGELOG](CHANGELOG.md#english). Releases are published as pre-releases on the [Releases](../../releases) page.

## Features

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Dock</b><br>
      Glass pill with refraction, highlight and shadow. Spring magnification, bottom, left or right, auto-hide and pinning by drag and drop.
    </td>
    <td width="33%" valign="top">
      <b>Glass icons</b><br>
      <code>dock.icon_style: "glass"</code> swaps the colored icons for a light glyph on a glass tile, live, without a restart. The default stays <code>original</code>.
    </td>
    <td width="33%" valign="top">
      <b>Per-app icon override</b><br>
      <code>icon_overrides</code> points an app at your own <code>.png</code> or <code>.ico</code>. A bad or removed file falls back to the icon extracted from the app.
    </td>
  </tr>
  <tr>
    <td valign="top">
      <b>Menu bar</b><br>
      Translucent veil with the Pomar menu, the focused app, the Window menu, clock and status items (Wi-Fi, Bluetooth, battery, volume).
    </td>
    <td valign="top">
      <b>Control Center</b><br>
      Wi-Fi, Bluetooth, airplane mode, Do Not Disturb, light or dark theme, brightness and volume in one glass panel.
    </td>
    <td valign="top">
      <b>Launcher</b><br>
      Central search on <code>Alt+Space</code> for apps, commands, settings and files. Everything stays local; see <a href="docs/launcher.md">docs/launcher.md</a> (Portuguese).
    </td>
  </tr>
  <tr>
    <td valign="top">
      <b>Theme bundle</b><br>
      Format, JSON schema and validator for a bundle that carries only settings and an app list, never icons or files. Apply it with <code>pomar.exe --import-theme &lt;folder&gt; [--dry-run]</code>: <code>--dry-run</code> only prints the plan and writes nothing; a real import keeps a snapshot of the previous <code>config.json</code> so you can restore it. See <a href="docs/theme-bundle.md">docs/theme-bundle.md</a> (Portuguese). Importing from the UI does not exist yet.
    </td>
    <td valign="top">
      <b>Glass Settings window</b><br>
      Size, magnification, position, bar, blur and refraction change live and are saved to <code>config.json</code>.
    </td>
    <td valign="top">
      <b>No administrator</b><br>
      Own per-user installer with a silent mode and an uninstaller. No telemetry and no network traffic of its own.
    </td>
  </tr>
</table>

<p align="center">
  <img alt="Glass Settings window with the dock at the bottom" src="docs/img/round2-settings.png" width="90%">
</p>

<p align="center">
  <img alt="Control Center over a dark wallpaper" src="docs/img/control-center-aurora.png" width="32%">
  <img alt="Control Center over a light wallpaper" src="docs/img/control-center-dune.png" width="32%">
  <img alt="Control Center over a colorful wallpaper" src="docs/img/control-center-meadow.png" width="32%">
</p>

<p align="center">
  <img alt="Dock over a dark wallpaper with the cursor on Notepad" src="docs/img/scene-aurora.png" width="48%">
  <img alt="Dock over a colorful wallpaper" src="docs/img/scene-meadow.png" width="48%">
</p>

Also: pinned apps from a shortcuts folder and/or `config.json`, running indicators, click to open or focus, work-area reservation, automatic config reload, no taskbar button (tray icon only), and hiding and restoring the Windows taskbar.

Planned: multiple monitors, Microsoft Store apps, a window overview and a cheaper background capture. See [docs/roadmap.md](docs/roadmap.md) (Portuguese).

## Quick start

**I just want to use it:** download `pomar-setup-<version>.exe` from [Releases](../../releases) and run it (see [Install](#install)).

**I want to run the code or try a PR** (Windows 11; needs GNU make and Git for Windows, see [Shortcuts with make](#shortcuts-with-make)):

```powershell
make dev
make try PR=123
```

- `make dev` builds a release and runs it with the test config `C:/pomar-teste/config.json` and `--keep-taskbar`, never touching `%APPDATA%\Pomar\config.json`.
- `make try PR=<n>` downloads the `.exe` from the PR's latest green CI run with `gh`, verifies its SHA256 and only then runs it, also with the test config.
- `make restore` gives the Windows taskbar back; `make check` runs the checks (on a Mac, `tools/mac/check.sh`).

To see the UI without running the app, open `ui/dev/index.html` in a browser (mock data).

## Install

**Requirements:** Windows 11 (tested on build 26300), 64-bit, with the WebView2 Runtime (built in). No administrator rights needed. Windows 10 is not validated.

Download `pomar-setup-<version>.exe` from [Releases](../../releases) and run it. It is Pomar's own installer (Rust + WebView2), per-user (`%LOCALAPPDATA%\Programs\Pomar`), no admin rights. Silent mode: `pomar-setup.exe /S [/D=<dir>] [/DESKTOP] [/NOSTARTUP] [/KEEPTASKBAR] [/LAUNCH]`. Uninstall from Installed apps or `uninstall.exe /S`. A portable zip and `SHA256SUMS.txt` are attached to each release.

Pomar has no taskbar button, only a tray icon. By default it hides the Windows taskbar while running and restores it on exit, on crash and at the next start (`pomar.exe --restore-taskbar` to do it by hand; `--keep-taskbar` or the Settings option to keep it).

To uninstall, use Installed apps, or run `uninstall.exe` from the install folder (`/S` for silent, with an exit code that reflects the real result; `/REMOVESETTINGS` to also delete `config.json` and its copies in `%APPDATA%\Pomar`, keeping the `Pinned` folder). The uninstaller asks Pomar to quit and waits for the Windows taskbar restoration; if Pomar does not close it stops without removing anything. The installer only writes to an empty folder or a previous Pomar install. The installer and the executable are not code-signed, so SmartScreen may warn.

## What Pomar touches

Pomar runs on top of Windows: the taskbar, Explorer, the Start menu, your wallpaper and the desktop icons stay as they are. It adds the dock at the bottom and the menu bar on top. The menu bar reserves desktop space by default (`bar.reserve_work_area`, default `true`); the dock reserves it only when `dock.reserve_work_area` is `true` (default `false`), otherwise maximized windows can sit behind the dock. For a Mac-like look, turn on "Automatically hide the taskbar" in Windows settings. To keep only the dock, use `"bar": { "enabled": false }` or `--no-bar`. To undo, quit Pomar and re-enable the taskbar if you hid it. Control Center actions (Wi-Fi, Bluetooth, theme, volume, brightness, notifications) change Windows on purpose and **persist after Pomar exits**.

## Known limitations

- Primary monitor only (bar and dock); multiple monitors and `explorer.exe` restarts were not tested.
- Microsoft Store and packaged apps are pinned by `AppUserModelID` when pinned from the menu or by dragging the open app; loose shortcuts that point into `WindowsApps` keep the versioned path. See [docs/dock-fixar.md](docs/dock-fixar.md) (Portuguese).
- Do Not Disturb toggles the user's notification switch; Windows has no public API for Focus Assist. Airplane mode turns Wi-Fi and Bluetooth off and on and remembers the previous state.
- Bluetooth devices are only listed: connecting or disconnecting opens Windows Settings. New Wi-Fi networks (with a password) also open Settings.
- Brightness works on internal displays (WMI). External monitors (DDC/CI) are not supported yet: the control is disabled.
- On Windows 11 build 26300 the official taskbar auto-hide has no effect; Pomar hides the taskbar window and Explorer keeps reserving the strip, so maximized windows stop at it.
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

On first run `%APPDATA%\Pomar\config.json` is created. The config keys are listed in [Configuration](#configuration).

### Shortcuts with `make`

GNU make. On Windows install it with `winget install ezwinports.make` plus Git for Windows; it works from PowerShell, cmd and Git Bash; without `make`, use the `cargo` commands above.

| Command | What it does |
|---|---|
| `make` or `make help` | Lists the commands |
| `make dev` | Windows: runs a release build with the test config `%LOCALAPPDATA%\pomar-teste\config.json` and `--keep-taskbar`. On macOS it says the app is Windows-only and runs `make check` |
| `make check` | macOS: `tools/mac/check.sh`. Windows: `cargo fmt --check`, `clippy -D warnings`, `cargo test` and the Node tests |
| `make build` | Windows: `cargo build --release --locked -p pomar` |
| `make test-config` | Creates `%LOCALAPPDATA%\pomar-teste\config.json` only if missing (per-user folder; refuses a folder owned by someone else) |
| `make try PR=<n>` | Windows: downloads `pomar-<sha>.exe` from the latest green CI run of the PR (needs `gh`), verifies its SHA256 against the log of the `check` job of the same run (fails on zero or several hash lines), stores the hash next to the exe, rechecks it at the final path, and only then runs it with the test config. Only PRs whose branch lives in `FernandoHaeser/pomar` are accepted |
| `make try-main` | Windows: like `try` but for the latest green push CI run of branch `main`; the artifact is `pomar-<run sha>.exe`, with the same SHA256 checks |
| `make restore` | Windows: `pomar.exe --restore-taskbar`; uses the local build if present (no hash check, only if owned by your user), otherwise a downloaded exe whose hash matches the one `try` saved |
| `make clean-test` | Deletes only `%LOCALAPPDATA%\pomar-teste` (asks first) |

These commands never touch `%APPDATA%\Pomar\config.json`. `make` looks for the Git for Windows `sh.exe` only in fixed folders (`%ProgramFiles%\Git`, `%ProgramW6432%\Git` and `%LOCALAPPDATA%\Programs\Git`), never through PATH or the current folder. If Git lives elsewhere, set `POMAR_GIT_SH` to the full path of its `sh.exe`; if nothing is found `make` stops and names `POMAR_GIT_SH`. The test folder is kept private (ACL for your user, SYSTEM and Administrators only) and the commands refuse it if anyone else has access. `make restore` prefers the local build `target\release\pomar.exe` **without a hash check** (it trusts what you compiled yourself, as long as the file is owned by your user); only without a local build does it use a downloaded exe, and then it rechecks the hash right before running it. An unknown target prints the command list.

## Configuration

The file lives at `%APPDATA%\Pomar\config.json` and reloads when saved. Example (the apps list is only an example; the real default list is File Explorer, Edge, Notepad, Calculator, Paint and Terminal, and every other value shown is the default):

```json
{
  "dock": {
    "icon_size": 56,
    "max_scale": 1.5,
    "magnify_radius": 140,
    "margin": 10,
    "position": "bottom",
    "reserve_work_area": false,
    "auto_hide": false,
    "icon_style": "original"
  },
  "glass": { "quality": "auto", "intensity": 1.0, "blur": 14, "mode": "auto" },
  "bar": { "enabled": true, "height": 28, "opacity": 0.55, "reserve_work_area": true, "auto_hide": false },
  "launcher": { "enabled": true, "hotkey": "alt+space", "take_over_win_key": true, "search_files": true, "remember_history": true },
  "desktop": { "reserve_area": true, "preserve_icons": true },
  "pinned_folder": "%APPDATA%\\Pomar\\Pinned",
  "apps": [{ "name": "Notepad", "path": "%WINDIR%\\notepad.exe", "args": "" }],
  "show_running_unpinned": true,
  "hide_windows_taskbar": true
}
```

| Key | What it does |
|---|---|
| `dock.icon_size` | Icon size in pixels (24 to 128) |
| `dock.max_scale` | Maximum magnification factor (1.0 to 2.5; 1.0 turns it off) |
| `dock.magnify_radius` | Cursor distance in pixels where magnification acts (40 to 400) |
| `dock.margin` | Distance between the dock and the screen edge (up to 200) |
| `dock.position` | `bottom`, `left` or `right` |
| `dock.icon_style` | `original` (default) shows the colored app icons; `glass` shows a light glyph on a glass tile. System apps use Pomar's own glyphs; other apps get a glyph computed from the icon, and the original icon appears when the result is not legible. A valid `icon_overrides` entry is shown as is, without a tile. Switching is live |
| `dock.reserve_work_area` | Reserves the work area (appbar) so windows do not sit behind the dock (default `false`) |
| `dock.auto_hide` / `dock.auto_hide_delay_ms` | Hides the dock when the cursor leaves, with a delay in milliseconds (0 to 2000; default 150) |
| `dock.magnify` / `dock.show_indicators` / `dock.launch_animation` | Magnification, running-app indicator and launch animation (all `true` by default) |
| `glass.quality` | `auto` (degrades by itself over the frame budget), `high`, `balanced`, `simple` (blur and tint only) or `flat` (translucent color, no capture) |
| `glass.intensity` | 0 to 1.5: strength of refraction, specular and shadow |
| `glass.blur` | 0 to 40: blur radius |
| `glass.mode` | `auto` (light or dark following the background), `light` or `dark` |
| `glass.frost` | 0.3 to 1.8: frost strength (default 1) |
| `glass.frame_budget_ms` | Shading budget per frame for `auto` (default 12) |
| `bar.enabled` | Turns the top bar on or off (`--no-bar` also turns it off) |
| `bar.height` | Bar height in pixels (22 to 48) |
| `bar.opacity` | Bar veil opacity (0 to 1) |
| `bar.reserve_work_area` / `bar.auto_hide` / `bar.auto_hide_delay_ms` | Reserves the top area, or hides the bar until the cursor touches the top edge, with a delay (0 to 2000) |
| `bar.show_battery_percent` / `bar.clock_24h` / `bar.show_date` | Battery percentage, 24-hour clock, date next to the clock |
| `launcher.enabled` / `launcher.hotkey` | Turns the launcher on and sets its hotkey (default `alt+space`) |
| `launcher.take_over_win_key` | The launcher takes the Windows key, `Win+S`, `Win+Q` and `Ctrl+Esc` (default `true`) |
| `launcher.search_files` / `launcher.remember_history` | File search and local history of opened items (both `true` by default) |
| `desktop.reserve_area` / `desktop.preserve_icons` | Reserves the bar and dock area on the desktop; saves and restores desktop icon positions (both `true` by default) |
| `pinned_folder` | Folder of shortcuts that become pinned items |
| `apps` | Pinned apps (`name`, `path`, `args`, and `aumid` for packaged apps); Pomar writes here when you pin |
| `pinned_order` / `open_order` | Order of pinned items and of open unpinned apps, written on drag and as apps open or close |
| `icon_overrides` | Own icon per app: map from the app key (lowercase executable path, or `aumid:<id>`) to a `.png` or `.ico` file with an absolute path, up to 1 MiB. The whole path must be local and plain: network or mapped drives, UNC and any symlink, junction or reparse point (including OneDrive placeholders) are refused before opening the file. `.svg` is not accepted yet. A missing, refused or invalid file falls back to the extracted icon and the cause goes once to `pomar.log`; removing the entry restores the original icon without a restart. Known limits: an `.ico` with a compressed bitmap is not supported (falls back to the extracted icon), and editing the file while keeping its size and modification time (to the millisecond) does not refresh the icon until the config or the file changes |
| `unpinned` | Items of `pinned_folder` removed by the user (Pomar hides them, never deletes files) |
| `language` | `auto` (Windows language), `pt-BR` or `en`, for the dock menu |
| `hide_windows_taskbar` | Hides the Windows taskbar while Pomar runs |
| `show_running_unpinned` | Shows open apps that are not pinned |
| `show_pomar_item` | Shows Pomar's own item in the dock (default `true`) |

Environment variables such as `%WINDIR%` and `%APPDATA%` are expanded.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) (both in Portuguese). Issues and pull requests in English are welcome.

## License and trademarks

[Apache-2.0](LICENSE). Pomar is independent and **not affiliated with, sponsored by or endorsed by** Apple Inc., Microsoft Corporation or Yadokari. All trademarks belong to their owners. The "Pomar" name and logo are not licensed for use as a trademark; forks should rename and rebrand (see [branding/brand.md](branding/brand.md)).

## Star history

<a href="https://star-history.com/#FernandoHaeser/pomar&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=FernandoHaeser/pomar&type=Date&theme=dark">
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=FernandoHaeser/pomar&type=Date">
    <img alt="Star history chart for FernandoHaeser/pomar" src="https://api.star-history.com/svg?repos=FernandoHaeser/pomar&type=Date">
  </picture>
</a>
