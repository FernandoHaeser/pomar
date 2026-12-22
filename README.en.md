<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.svg">
    <img alt="Pomar: the free dock for Windows 11" src="docs/assets/banner-light.svg" width="100%">
  </picture>
</p>

<p align="center">
  <a href="LICENSE"><img alt="License Apache-2.0" src="docs/assets/badge-license.svg"></a>
  <img alt="Platform Windows 11" src="docs/assets/badge-platform.svg">
  <img alt="Built with Rust" src="docs/assets/badge-rust.svg">
  <img alt="Status alpha" src="docs/assets/badge-status.svg">
</p>

<p align="center"><a href="README.md">Português</a> · English</p>

## What it is

Pomar is a free, open source **app dock for Windows 11**: a glass shelf at the bottom of the screen whose icons grow under the cursor, with running-app indicators and click-to-open or click-to-focus. It is written in Rust, runs as a single ordinary process, and **injects nothing into Explorer**: it only uses public Windows APIs.

<p align="center">
  <img alt="The Pomar dock with the cursor over Terminal" src="docs/img/scene-dune.png" width="720">
</p>

> **Status: alpha.** It works, but there is no installer or published binary yet, and there are known limitations (primary monitor only, transparent area above the dock captures clicks, Store apps matched by executable name, untested at non-100% DPI).

## What works today

- Borderless always-on-top dock with DWM blur and rounded corners
- Pinned apps from a shortcuts folder and/or `config.json`; real icons from the apps
- Hover magnification, name label, running indicator, click to open or focus
- Work-area reservation (appbar) or auto-hide
- Right-click menu and automatic config reload

Planned: drag to reorder, Store apps, multiple monitors, then a menu bar, a launcher, a window overview and a window theme. See [docs/roadmap.md](docs/roadmap.md) (Portuguese).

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
