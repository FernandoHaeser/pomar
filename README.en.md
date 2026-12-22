<p align="center">
  <img alt="Pomar" src="branding/logo/logo-horizontal.svg" width="320">
</p>

<p align="center"><b>The free dock for Windows 11.</b></p>

<p align="center">Apache-2.0 · Windows 11 · Rust · alpha</p>

<p align="center"><a href="README.md">Português</a> · English</p>

## What it is

Pomar is a free, open source **app dock for Windows 11**: a glass shelf at the bottom of the screen whose icons grow under the cursor, with running-app indicators and click-to-open or click-to-focus. It is written in Rust, runs as a single ordinary process, and **injects nothing into Explorer**: it only uses public Windows APIs.

<p align="center">
  <img alt="The Pomar dock with the cursor over Terminal" src="docs/img/scene-dune.png" width="720">
</p>

> **Status: alpha.** It works, but there is no installer or published binary yet, and there are known limitations (primary monitor only, transparent area above the dock captures clicks, Store apps matched by executable name, untested at non-100% DPI).

## What works today

- **Dock:** floating glass pill (edge refraction, specular highlight, soft shadow, light/dark adaptation) at the bottom, left or right; spring magnification where neighbours move apart; a grip line to resize icons by dragging (right-click for auto-hide, magnification and position); own icons for a few default apps
- **Menu bar:** soft translucent veil with adjustable height and opacity, focused app, Window menu, clock and status items
- **Control Center:** Wi-Fi, Bluetooth, airplane mode, Do Not Disturb, dark mode, brightness and volume
- **System:** no taskbar button (tray icon only), hides and restores the Windows taskbar, glass Settings window that applies live, own installer
- Pinned apps from a shortcuts folder and/or `config.json`, running indicator, click to open or focus, work-area reservation or auto-hide, automatic config reload

Planned: drag to reorder, Store apps, multiple monitors, a launcher and a window overview. See [docs/roadmap.md](docs/roadmap.md) (Portuguese).

## Install

Download `pomar-setup-<version>.exe` from [Releases](../../releases) and run it. It is Pomar's own installer (Rust + WebView2), per-user (`%LOCALAPPDATA%\Programs\Pomar`), no admin rights. Silent mode: `pomar-setup.exe /S [/D=<dir>] [/DESKTOP] [/NOSTARTUP] [/KEEPTASKBAR] [/LAUNCH]`. Uninstall from Installed apps or `uninstall.exe /S`. A portable zip and `SHA256SUMS.txt` are attached to each release.

Pomar has no taskbar button, only a tray icon. By default it hides the Windows taskbar while running and restores it on exit, on crash and at the next start (`pomar.exe --restore-taskbar` to do it by hand; `--keep-taskbar` or the Settings option to keep it).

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


## What is new (0.2)

- Liquid-glass material of our own (blur, edge refraction, specular rim, shadow, light/dark adaptation).
- Top menu bar (appbar) with focused app, clock and status items.
- Control Center: Wi-Fi, Bluetooth, airplane mode, Do Not Disturb, dark mode, brightness and volume. See the [test report](docs/test-report.md) (pt-BR) for what was verified on real hardware.
