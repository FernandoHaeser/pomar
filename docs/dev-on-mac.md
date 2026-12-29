# Developing on a Mac (draft)

Status: draft from the F4-T1 spike and F4-T2 script. Measured on an Apple Silicon Mac, `stable` 1.99.1 and MSRV 1.92.0, branch `chore/mac-dev-loop` based on `2b8252e`.

The crate targets Windows only, so the Mac cannot run the app or its Rust tests. The Mac loop is: formatting, a cross `clippy` against the Windows target, and the Node tests. CI on `windows-latest` and a physical Windows machine remain the source of truth.

## One-time setup

```sh
rustup target add x86_64-pc-windows-msvc --toolchain stable
cargo install cargo-xwin --version 0.25.0 --locked
rustup toolchain install 1.92.0 --profile minimal --target x86_64-pc-windows-msvc
nvm install 22.24.0
```

Versions are pinned: `cargo-xwin` 0.25.0, Rust 1.92.0 and `stable`, Node 22.24.0 (nvm checks the Node download checksum itself). `cargo-xwin` downloads the MSVC CRT and Windows SDK on first use (about 1.1 GB in `~/Library/Caches/cargo-xwin`). Running it accepts the Microsoft license for that download: set `XWIN_ACCEPT_LICENSE=1`, which `tools/mac/check.sh` does by default.

Homebrew installs `rustup` keg-only, so `cargo` on `PATH` may be Homebrew's own toolchain without the Windows target. `tools/mac/check.sh` puts the rustup toolchain first. When running cargo by hand, do the same:

```sh
export PATH="$(dirname "$(rustup which cargo)"):$HOME/.cargo/bin:$PATH"
```

## Daily loop

```sh
tools/mac/check.sh
```

Runs, in order, and exits non-zero if any step fails:

1. `cargo fmt --check`
2. `cargo xwin clippy --target x86_64-pc-windows-msvc --workspace --all-targets --locked -- -D warnings` (same flags as CI)
3. `node --test tests/*.test.mjs`

Options:

- `--no-rust`: only the Node tests.
- `--no-node`: only the Rust steps.

If `cargo-xwin` or the Windows target is missing, the clippy step is skipped with a visible `SKIPPED` line (the cross check is optional; CI is the gate). If `node` is older than 22, the script tries `nvm use 22` and otherwise fails with an install hint.

## Spike results (F4-T1)

| Command | Result | Time |
| --- | --- | --- |
| `cargo xwin check --target x86_64-pc-windows-msvc --workspace --locked` | exit 0 | 37s cold dependencies (plus a one-time 1m05s CRT and SDK download) |
| same, nothing changed | exit 0 | 0.6s |
| `cargo xwin clippy ... --workspace --all-targets --locked -- -D warnings` | exit 0 | 2.4s after the check above |
| `RUSTUP_TOOLCHAIN=1.92.0 cargo xwin check ... --target-dir target/msrv` | exit 0 | 25s cold |

Verdict: viable. `embed-resource`, `webview2-com-sys`, `tao`, `wry` and the installer crate pass `check` and `clippy` when cross-compiled. Linking was not exercised: `check` and `clippy` do not link, so link errors, COM behavior, WebView2 and the glass layer are only proven by CI and a Windows machine.

Smoke test of `tools/mac/check.sh`: a temporary `v.len() == 0` in `src/main.rs` made it exit 1 (`clippy::len_zero`); reverting it made it exit 0.

## Disk used and how to remove

| Item | Size | Remove |
| --- | --- | --- |
| xwin CRT/SDK cache | 1.1 GB | `rm -rf ~/Library/Caches/cargo-xwin` |
| `cargo-xwin` binary | 8.5 MB | `cargo uninstall cargo-xwin` |
| Windows target, stable | 118 MB | `rustup target remove x86_64-pc-windows-msvc --toolchain stable` |
| Toolchain 1.92.0 (with its Windows target) | 629 MB | `rustup toolchain uninstall 1.92.0` |
| Node 22.24.0 | 199 MB | `nvm uninstall 22.24.0` |
| `target/` build output (gitignored) | about 1 GB | `cargo clean` |

## What the Mac does not prove

Glass and backdrop capture, DPI scaling, multiple monitors, performance, and anything that needs the linker or a running window.
