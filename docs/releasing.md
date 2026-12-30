---
description: What CI runs, how the Windows and Linux packages are built, and the installer code no workflow runs yet
read_when: CI, workflow, build, package, download, test build, installer, version, nightly, slow CI tests, nextest, test partitions
type: howto
status: current
last_verified: 2026-12-27
covers:
  - .github/workflows/ci.yml
  - scripts/linux_packages.sh
  - scripts/macos_app.sh
  - scripts/macos_dmg.sh
  - scripts/make_icons.py
  - packaging/windows/renandaw.iss
---

# CI and builds

One workflow, [`ci.yml`](../.github/workflows/ci.yml), checks every pull request and every push to
`main`. A newer push to the same branch cancels the run before it, and a change of documents alone
starts none.

| Job | Runs |
|---|---|
| `checks` | formatting, licence headers, the document and script checks, `cargo clippy` |
| `tests` | the whole test suite on Linux, in three parts at once |
| `windows` | the Windows package |
| `linux` | the Linux package |
| `ci` | green when all of the above are; the one check to require |

## Test builds

The `windows` and `linux` jobs keep their package as an artifact of the run for 14 days: open the
run on GitHub › Artifacts. They build with link-time optimization off and 16 code generation units,
which makes the build faster and the programs a little larger and slower than a release's.

## Packages

| Package | Contents |
|---|---|
| `renandaw-windows-x86_64` | `renandaw.exe`, `renandaw-cli.exe`, `renandaw-plugin-host.exe`, `renandaw-lua-runner.exe` and the Faust libraries in `faust/`; static C runtime, so no Visual C++ redistributable is needed |
| `renandaw-linux-x86_64` | the same four programs and `faust/`; needs `libasound2` |

`renandaw` is the desktop app and `renandaw-cli` the command-line tool. `renandaw-plugin-host` is the
process plug-ins run in ([ADR 0006](decisions/0006-plug-in-hosting.md)), and `renandaw-lua-runner` the
one a surface program's Lua script runs in ([surface programs](spec/surface-programs.md)). The app
looks for both in its own folder, so the four stay side by side. Each package also holds `LICENSE`,
`NOTICE`, `README.md`, `ATTRIBUTION.md` and the licences of the code ported from other projects.

## Versions

Versions follow [Semantic Versioning](https://semver.org). The workspace version is in `Cargo.toml`.

## Not set up yet

The code below came with the project and is kept, but no workflow of this repository runs it.

### Nightly

The updater ([spec](spec/updates.md)) looks for a GitHub release tagged `nightly`. None is published
here, so it finds no update.

### A nightly without macOS

The updater handles a nightly that lacks one system's package; see its spec.

### Installers

[`packaging/windows/renandaw.iss`](../packaging/windows/renandaw.iss) (Inno Setup),
[`scripts/linux_packages.sh`](../scripts/linux_packages.sh) (deb, AppImage and Flatpak),
[`scripts/macos_app.sh`](../scripts/macos_app.sh) and
[`scripts/macos_dmg.sh`](../scripts/macos_dmg.sh) make the installers
[ADR 0042](decisions/0042-installers.md) describes.
[`scripts/make_icons.py`](../scripts/make_icons.py) makes the icons from
`assets/brand/renandaw-icon.png`.
