<p align="center">
  <img alt="Pomar" src="branding/logo/logo-horizontal.svg" width="320">
</p>

<p align="center"><b>The free dock for Windows 11.</b></p>

<p align="center">Apache-2.0 · Windows 11 · Rust · release candidate 0.0.1-rc.1</p>

<p align="center"><a href="README.md">Português</a> · English</p>

## What it is

Pomar is a free, open source **app dock for Windows 11**: a glass shelf at the bottom of the screen whose icons grow under the cursor, with running-app indicators and click-to-open or click-to-focus. It is written in Rust, runs as a single ordinary process, and **injects nothing into Explorer**: it only uses public Windows APIs.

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

To uninstall, use Installed apps, or run `uninstall.exe` from the install folder (`/S` for silent, `/REMOVESETTINGS` to also delete `%APPDATA%\Pomar`). The uninstaller closes Pomar and restores the Windows taskbar. The installer and the executable are not code-signed, so SmartScreen may warn.

## Known limitations

- Primary monitor only (bar and dock); multiple monitors and `explorer.exe` restarts were not tested.
- Tested at 100%, 125% and 150% display scale, on Windows 11 only.
- When pressing the Windows key in quick bursts, SearchHost focus flashes briefly in about 3.2% of measured bursts; the dock was missing in about 0.4% of test captures.
- Behavior with the lock screen was not validated.
- The glass background comes from a screen capture (3 fps idle, 30 fps animating): DRM-protected video renders black.
- The transparent area above the dock captures mouse clicks.
- Installer and executable are unsigned.

## Build and run

Requirements: Windows 11 (WebView2 Runtime is built in), stable Rust 1.85+ with the MSVC toolchain and Visual Studio Build Tools (C++).

```powershell
cargo build --release
.\target\release\pomar.exe
.\target\release\pomar.exe --config C:\path\to\config.json
```

On first run `%APPDATA%\Pomar\config.json` is created. The config keys are listed in the [Portuguese README](README.md#configuração).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) (both in Portuguese). Issues and pull requests in English are welcome.

## License and trademarks

[Apache-2.0](LICENSE). Pomar is independent and **not affiliated with, sponsored by or endorsed by** Apple Inc., Microsoft Corporation or Yadokari. All trademarks belong to their owners. The "Pomar" name and logo are not licensed for use as a trademark; forks should rename and rebrand (see [branding/brand.md](branding/brand.md)).


