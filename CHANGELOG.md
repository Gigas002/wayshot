# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0] - 2026-12-22

### Changed

- Tags no longer publish to crates.io for now: a release is on GitHub only.
- `jxl`: jxl-encoder 0.4 (was 0.3).
- Default features are `png`, `jxl-libjxl` and `logger`; `jpeg` and `webp` are opt-in.
  `png` is new and only names PNG, which is always built in.

## [0.2.0] - 2026-12-14

### Changed

- wayshot expands `~`, `$NAME` and `${NAME}` in the screenshot path itself; `shellexpand` is
  gone, and with it shell defaults (`${NAME:-x}`) and `~user`. An unset variable is now a
  usage error naming it (exit 2); the screenshot went into the current directory.
- Dependency requirements name only the major version (`clap = "4"`, not `"4.6"`).
- On waycapture 0.2, whose API names no consumer (`CaptureConnection`, …). Live tests run
  when `WAYCAPTURE_LIVE_TESTS=1` (was `WAYSHOT_LIVE_TESTS` or `WAYSIP_LIVE_TESTS`).

## [0.1.2] - 2026-12-14

### Fixed

- wayshot on KWin (`kwin`): a `-G` region partly off the outputs is clipped to them, and one
  on no output fails with "is on no output", as on other compositors; KWin padded the first
  with transparent pixels and captured the second as a transparent image.

## [0.1.1] - 2026-12-13

### Removed

- **Breaking**: the notification's click action ("Open Folder", `[notification] action`):
  clicking a notification is the notification daemon's job. A config that still sets
  `action` is rejected by name. The `notifications` feature no longer pulls in `libc`.

## [0.1.0] - 2026-12-13

First release of this wayshot, split from wayshot's monorepo (`experimental/monorepo`,
598cf66). It continues wayshot 1.7 over [waycapture](https://github.com/gigas002/waycapture)
and ext-image-copy-capture; the selector, the color picker and freezing became their own
tools.

### Added

- `kwin` feature: capture on KDE through KWin's ScreenShot2 when the compositor lacks
  ext-image-copy-capture.
- `jxl-libjxl`: JPEG XL over the system libjxl, the default; `jxl` (jxl-encoder) remains.
- `--stdout`: stdout has its own flag; FILE is a path only (`-` exits 2 naming `--stdout`).
- Crates `wayshot-core` (encodings, file names) and `wayshot-app` (the screenshot use case).

### Changed

- JPEG XL's default effort is 3 (was 7): about 3x faster, files 5 % larger.
- `-G` regions are clipped to the bounding box of all outputs.
- `--list-outputs` works without ext-image-copy-capture (GNOME, KDE without `kwin`).
- Errors name a missing protocol, and the region on no output.

### Removed

- `--color` (now `waypicker`), `--no-freeze` (now `wayfreeze`), `-g` and the selector (now
  `waysip`: `wayshot -G "$(waysip)"`), and `--clipboard` (`wayshot --stdout | wl-copy`); a
  config still setting their keys exits 2 naming them.
- `--completions`, the man pages, the Makefile, the Nix flake, CONTRIBUTING.md and
  CODE_OF_CONDUCT.md.
