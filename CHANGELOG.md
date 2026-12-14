# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- wayshot expands `~`, `$NAME` and `${NAME}` in the screenshot path itself; `shellexpand` is
  gone, and with it shell defaults (`${NAME:-x}`) and `~user`. An unset variable is now a
  usage error naming it (exit 2); the screenshot went into the current directory.
- Dependency requirements name only the major version (`clap = "4"`, not `"4.6"`).

### Added

- wayshot: `kwin` feature, capture on KDE through KWin's ScreenShot2 when the compositor
  lacks ext-image-copy-capture (wayshot-app's `KWinBackend` and `SystemBackend`);
  `make install FEATURES=kwin` installs a `.desktop` file granting ScreenShot2.
- README: JPEG XL encoders compared (`jxl` against `jxl-libjxl`): time, memory and size at
  efforts 1, 3, 7 and 9, lossy and lossless.

- `waypicker`, a new binary: `waypicker [-f plain|hex|hexalpha|rgb|rgba|hsl] [X,Y]` prints
  the color of the pixel at a point, taken from the argument or from stdin
  (`waysip -p | waypicker -f hex`); it replaces wayshot's removed `--color`.

- wayshot: `jxl-libjxl`, a second JPEG XL backend over the system libjxl (jpegxl-rs), with the
  same `[encoding.jxl]` settings; `jxl` (jxl-encoder) is used when both are on.
- Every crate ships its own `LICENSE` (BSD-2-Clause for `waycapture-*`, GPL-3.0-or-later for
  `wayshot`, MIT for `waysip-*`) and sets its license in its own `Cargo.toml`.

### Changed

- wayshot has its own repository, split from wayshot's monorepo branch
  (`experimental/monorepo`, 598cf66).
- JPEG XL's default effort is 3 (was 7), still lossy at distance 1.0: three 1080p
  screenshots take 188 ms instead of 593 ms with libjxl, files 5 % larger.
- JPEG XL is encoded with the system libjxl (jpegxl-rs) by default: the default features
  list `jxl-libjxl` instead of `jxl`, and with both on, libjxl is used. A default build
  needs libjxl. The `libjxl` gate level is now `jxl-encoder`.
- `-G` regions are clipped to the bounding box of all outputs: a part beyond every
  output is left out (`-G '0,0 60000x60000'` allocated ~14 GB); gaps between outputs stay.
- waycapture-core's `Frame::into_pixels` crops and turns a frame before converting it, so
  only the pixels kept are converted (`wayshot -G` on a small region: about 5x faster to
  read), and leaves the frame's memory as it is. New: `converted_color`.
- Every crate is version 0.1.0, wayshot and the waysip crates included (they share the
  workspace's version).

- New crate `wayshot-core`: wayshot's encoding formats, their codecs and encoder settings
  move there from the binary (its `jpeg`, `pnm`, `qoi`, `webp`, `avif`, `jxl` and
  `jxl-libjxl` features turn on wayshot-core's). `--help` and completions are unchanged.
- wayshot-core's `PngSettings` take its own `PngCompressionType` and `PngFilterType`
  (with `from_name`), so its callers need no `image` codec types.
- Screenshot file names (`strftime` formats, `DEFAULT_FILE_NAME_FORMAT`) move to
  wayshot-core's `file_name`, which takes the time as an argument.
- New crate `wayshot-app`: the screenshot use case (a `Request` of a `Target`, the cursor
  and the encoding → frames → image → encoded bytes, `screenshot` / `write_screenshot`)
  behind wayshot-core's `Backend` port, with its `WaylandBackend`. The wayshot binary keeps the
  command line, the interactive choosers, files, stdout and notifications.
- The wayshot binary depends on wayshot-app only, which re-exports what it needs
  (`parse_slurp_geometry`, `LogicalRegion`, `CaptureError`, wayshot-core's encoding and
  file names); it no longer depends on `image`.

- waycapture-wayland makes no images: `screenshot`, `screenshot_all`, `screenshot_outputs`
  and `screenshot_freeze` return a `Shot` (frames, region, scale) and
  `screenshot_single_output` / `screenshot_toplevel` a `waycapture_core::Frame` over
  `FrameMemory`; `waycapture_core::compose` (feature `image`) makes the image.
  `capture_frame_copies` is `capture_frames`; `FrameCopy`, `FrameData`, the `image`
  dependency and the `png`, `jpeg`, `qoi`, `webp` and `avif` features are gone (the
  default features are `capture`, `egl`, `screencast`). wayshot composes the image itself.

- waycapture-wayland: screenshots sit behind a new `capture` feature (on through `png`,
  the codec features and `dmabuf`); without features the crate only describes outputs, for
  crates that capture nothing. The `testing` harness reads outputs through
  smithay-client-toolkit (`testing::outputs`); `Sway::wayshot` needs `capture`.
- One slurp geometry tokenizer for both families: waycapture-core's `split_slurp_geometry`
  (with `SlurpParts`). wayshot's `-G` still takes whole pixels and no label; waysip's boxes
  still take floats and ignore a label. waysip-core's `BoxInfoError::InvalidBoxCoordsString`
  and `InvalidBoxSizeString` are now `BoxInfoError::Syntax`, so a malformed `waysip -b`
  line reads like `Invalid box: invalid geometry: expected 'x,y', got 'not'`.
- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Every crate moved into `crates/`.
- `wayshot-core` is renamed `waycapture-core` (`use waycapture_core::…`).
- The crate rules moved from `docs/CRATES.md` to `crates/README.md`.
- `crates/README.md` is the crate spec for every family (`waycapture`, `wayshot`, `waypicker`,
  `waycast`, `wayfreeze`, `waysip`); `crates/EXCEPTIONS.toml` lists where the code doesn't
  follow it yet, and the `crates` gate accepts exactly those.
- wayshot's default features are `jpeg`, `webp`, `jxl` and `logger`; `pnm`, `qoi`, `avif`,
  `completions` and `notifications` are opt-in.

### Removed

- **Breaking**: the notification's click action ("Open Folder", `[notification] action`):
  clicking a notification is the notification daemon's job. A config that still sets
  `action` is rejected by name. The `notifications` feature no longer pulls in `libc`
  (wayshot forked a child to wait for the click).
- The `completions` feature (`--completions <SHELL>`) of wayshot and waysip, with
  `clap_complete` and `clap_complete_nushell`; `--completions` is now an unknown flag (exit 2).
- The READMEs' badges (wayshot's and waycapture-wayland's) and the README's portal integration, installation, support and
  thanks sections.
- CONTRIBUTING.md, CODE_OF_CONDUCT.md and `.envrc` (direnv for a Nix flake that is gone),
  left from the old repository.
- The Makefile: build with cargo; the README shows how to install the `.desktop` files that
  `kwin` builds need.
- The man pages (`wayshot(1)`, `wayshot(5)`, `wayshot(7)`), their scdoc build script and
  the `crates/wayshot/docs` link: `wayshot --help` and `examples/config.toml` remain.

- wayshot: `--color` and the `color_picker` feature; colour picking leaves wayshot.
- wayshot: `--no-freeze` and `[base] freeze`; a config with `freeze` exits 2 naming it.
- wayshot: `-g`/`--geometry`, `--geometry-foreground-color`, `--geometry-background-color`,
  the `selector` feature and libwaysip, `[base] geometry_*_color` and `[geometry]` (a config
  with them exits 2 naming the key). Select a region with `wayshot -G "$(waysip)"`.
- wayshot: `--clipboard`, `[base] clipboard`, the `clipboard` feature and wl-clipboard-rs
  (a config with `clipboard` exits 2 naming it); use `wayshot - | wl-copy`. Notifications say
  "saved to" or "taken".

### Fixed

- wayshot on KWin (`kwin`): a `-G` region partly off the outputs is clipped to them, and one
  on no output fails with "is on no output", as on other compositors; KWin padded the first
  with transparent pixels and captured the second as a transparent image.
- CI failed in every build job since waycast's PipeWire stream (5858f14 and later): the
  images lacked `libpipewire` (`libpipewire-0.3.pc`) and `clang` (bindgen). Every workflow
  that builds installs both; `deploy_waycapture.yml` also `libjxl`, now the default.
- `wayshot --list-outputs` (and `-json`, `-info`) failed on a compositor without
  ext-image-copy-capture (GNOME, KDE without `kwin`); they now list the outputs there.
- wayshot(1) named zwlr_screencopy_v1 ("such as sway and river"), which wayshot no longer
  uses, and listed no `kwin` feature.
- On a compositor without ext-image-copy-capture (KDE, GNOME), every binary said "bind
  error: the requested global was not found in the registry": it now names the protocol
  (`Cannot find required wayland protocol: ext_image_copy_capture_manager_v1`).
- A region or point on no output was "no outputs supplied" (and wayshot logged an ERROR
  line first): waycapture-wayland's `Error::RegionOnNoOutput` names the region, waypicker
  says "no output has the point (X, Y)".

## [1.9.0] - 2026-12-09

### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Never run deploy workflows on `experimental/*` branches.

## [1.8.0] - 2026-12-08

### Added

- `wayshot-core` headless domain crate (BSD-2-Clause, `#![forbid(unsafe_code)]`) holding
  regions, transforms, SHM pixel conversion and stride row extraction, resize filter planning,
  slurp geometry parsing, and color formatting.
- `--no-config` CLI flag to ignore the default configuration file and use built-in defaults.

### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Unified all workspace crates (`wayshot-core`, `libwayshot`, `wayshot`) under version `1.8.0`.
- Refactored `libwayshot` and `wayshot` into layered directory modules with workspace lints
  (`missing_docs`, `unsafe_code = "deny"`), port-based application orchestration, and
  structured `thiserror` error types (removing `eyre`).
- Default PNG compression level is `3` (matching the November audit speedup) and opaque RGBA
  captures drop the unused alpha channel before PNG encoding.
- Invalid CLI usage, invalid `--geometry-string`, invalid `--file-name-format`, and missing or
  invalid config files now exit with status `2` (runtime/Wayland errors exit `1`; `BrokenPipe`
  exits `0`).
- `config.toml` rejects unknown keys/tables and invalid option values (`#[serde(deny_unknown_fields)]`).
- Moved the example config to `examples/config.toml` and verified it matches built-in defaults.

### Fixed

- `wayshot-core::bounding_box` saturates extreme coordinate spans instead of truncating to
  `u32`, and `Transform::map_pixel` uses saturating subtraction to avoid underflow on
  degenerate sizes.
- `wayshot --color` now conflicts with `--toplevel` and `--choose-toplevel` (exit code 2),
  and `config.toml` rejects out-of-range or non-finite `[encoding.jxl]` `distance` (`0.0..=25.0`)
  and `effort` (`1..=10`) values at load time.
- `wayshot/build.rs` waits for `scdoc` child processes to finish before gzipping man pages and
  declares `cargo:rerun-if-changed` on `docs/*.scd`.

### Removed

- Removed the in-repo Nix flake (`flake.nix`, `flake.lock`), `nix/` packaging/module files,
  and `.github/workflows/nix.yml`.

## [1.7.1-wayshot] - 2026-11-08
### wayshot 1.7.1

#### Added

- **`-G` / `--geometry-string`** to capture a fixed region from a geometry string (e.g. `wayshot -G "$(slurp)"`) by [@Gigas002](https://github.com/Gigas002) in [#460](https://github.com/waycrate/wayshot/pull/460)
- unit tests and CLI integration tests, run in CI against a real (headless sway) compositor by [@Gigas002](https://github.com/Gigas002) in [#426](https://github.com/waycrate/wayshot/pull/426) and [#427](https://github.com/waycrate/wayshot/pull/427)

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- use libc's `fork` instead of rustix for clipboard and notifications by [@Gigas002](https://github.com/Gigas002) in [#450](https://github.com/waycrate/wayshot/pull/450)
- Nix package: build man pages with `scdoc`, and only pull in `pango` when the selector or color picker is enabled by [@id3v1669](https://github.com/id3v1669) in [#430](https://github.com/waycrate/wayshot/pull/430)

#### Fixed

- forked clipboard child no longer keeps the parent's stdio open, and exits once the clipboard copy is done by [@Gigas002](https://github.com/Gigas002) in [#427](https://github.com/waycrate/wayshot/pull/427)
- man pages were not installed by the Nix package by [@id3v1669](https://github.com/id3v1669) in [#430](https://github.com/waycrate/wayshot/pull/430)
- removed broken CLI integration tests by [@Gigas002](https://github.com/Gigas002) in [#455](https://github.com/waycrate/wayshot/pull/455)

#### Breaking Changes

- **`-g` / `--geometry`** no longer takes a value and only starts interactive region selection; geometry strings moved to **`-G` / `--geometry-string`** by [@Gigas002](https://github.com/Gigas002) in [#460](https://github.com/waycrate/wayshot/pull/460)
    - **Migration:** replace `wayshot -g "$(slurp)"` with `wayshot -G "$(slurp)"`.

## [1.6.0] - 2026-08-04

### libwayshot 0.9.0

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

### wayshot

#### Added

- list outputs and toplevels as json by [@Diax170](https://github.com/Diax170) in [#387](https://github.com/waycrate/wayshot/pull/387)
- Nix module and repackaged flake with feature flags by [@id3v1669](https://github.com/id3v1669) in [#392](https://github.com/waycrate/wayshot/pull/392)
- install manpages in Nix package by [@Diax170](https://github.com/Diax170) in [#393](https://github.com/waycrate/wayshot/pull/393)
- shell completions added to Nix flake by [@Diax170](https://github.com/Diax170) in [#386](https://github.com/waycrate/wayshot/pull/386)

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- remove invalid changelog from flake.nix by [@Diax170](https://github.com/Diax170) in [#388](https://github.com/waycrate/wayshot/pull/388)
- allow negative coordinates in geometry string by [@theripper-1920](https://github.com/theripper-1920) in [#418](https://github.com/waycrate/wayshot/pull/418)
- improve Nix flake and add flake.lock update action by [@Diax170](https://github.com/Diax170) in [#377](https://github.com/waycrate/wayshot/pull/377)

#### Breaking Changes

- use identifier to select toplevel by [@Decodetalkers](https://github.com/Decodetalkers) in [#381](https://github.com/waycrate/wayshot/pull/381)

## [1.5.0] - 2026-05-26

### libwayshot 0.8.0

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

### wayshot

#### Added

- Cargo **features** gating **clipboard**, **color picker**, **logger**, **notifications**, **selector**, **AVIF**, and **JPEG XL** ([#306](https://github.com/waycrate/wayshot/pull/306), [@Gigas002](https://github.com/Gigas002)).
- extended **`[notification]`** config: `icon`, `timeout_ms`, `urgency`, `app_name`, `success_summary`, `failure_summary`, `sound_name`, `transient`, `category` ([@Gigas002](https://github.com/Gigas002)).
- split CLI implementation into focused modules (`clipboard`, `color_picker`, `notification`, `logger`, `screenshot`, …) ([#306](https://github.com/waycrate/wayshot/pull/306), [@Gigas002](https://github.com/Gigas002)).
- **Freeze** before capture is **on by default**; set **`freeze`** in config, or pass **`--no-freeze`** on the CLI to disable (same idea as notifications) ([#309](https://github.com/waycrate/wayshot/pull/309), [@Gigas002](https://github.com/Gigas002)).
- **`--delay`** before taking the shot ([#318](https://github.com/waycrate/wayshot/pull/318), [@Gigas002](https://github.com/Gigas002)).
- **shell completions** generation ([#319](https://github.com/waycrate/wayshot/pull/319), [@Gigas002](https://github.com/Gigas002)).
- optional **geometry string** after **`-g`** (e.g. `wayshot out.png -g $"$(waysip -d)"`) ([#333](https://github.com/waycrate/wayshot/pull/333), [@Gigas002](https://github.com/Gigas002)).
- **`--geometry-foreground-color`** and **`--geometry-background-color`** for the region overlay ([#335](https://github.com/waycrate/wayshot/pull/335), [@saghen](https://github.com/saghen)).
- **`[geometry]`** config (**`foreground_color`**, **`background_color`**) for the region overlay ([`252c175`](https://github.com/waycrate/wayshot/commit/252c175f187b07b78c74f979ed2d06e42d8ca56b), [@saghen](https://github.com/saghen)).
- **`[notification]`** **`action`** config for a custom shell command when the notification is clicked ([`8039061`](https://github.com/waycrate/wayshot/commit/803906125b8c1a54c6c793d3e1dcd7beb684b62b), [@Suryansh-Dey](https://github.com/Suryansh-Dey)).
- **`--color`** optional output **format** (`plain`, `hex`, `hex-alpha`, `rgb`, `rgba`, `hsl`) ([`d32e90c`](https://github.com/waycrate/wayshot/commit/d32e90c639def18ed22e4b7ddce029e9faf4e632), [@Gigas002](https://github.com/Gigas002) and [@0xsamalt](https://github.com/0xsamalt)).
- **`--open-location`** to open the saved image path ([#283](https://github.com/waycrate/wayshot/pull/283), [@Suryansh-Dey](https://github.com/Suryansh-Dey)).
- **`--silent`** alias **`--no-notifications`** ([`19a605b`](https://github.com/waycrate/wayshot/commit/19a605b4fb0d5f6fc8b14401ff1a2522403cb50e), [@Gigas002](https://github.com/Gigas002)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- **Nix** flake dev shell and package ([#336](https://github.com/waycrate/wayshot/pull/336), [@saghen](https://github.com/saghen)).
- CI split into workflow files, plus **`cargo deny`** and related checks ([#315](https://github.com/waycrate/wayshot/pull/315), [@Gigas002](https://github.com/Gigas002)).
- JPEG XL (**`jxl`** feature): **[jxl-encoder](https://github.com/imazen/jxl-encoder)** (pure Rust, **AGPL-3.0-or-later**) replaces **jpegxl-rs** and system **libjxl**. **`[encoding.jxl]`** keys (`lossless`, `distance`, `effort`) are unchanged; encoded files may differ slightly from libjxl at the same settings. CI and the Nix flake no longer install **libjxl**.

#### Fixed

- **`color_picker`** / **`selector`** feature wiring and docs ([#339](https://github.com/waycrate/wayshot/pull/339), [@saghen](https://github.com/saghen)).
- **Dependabot** GitHub Actions config regression ([#345](https://github.com/waycrate/wayshot/pull/345), [@Gigas002](https://github.com/Gigas002)).
- clipboard uses explicit **MIME** types per encoding instead of autodetect ([`be5683b`](https://github.com/waycrate/wayshot/commit/be5683b116be0ad8e9a7ecbc0ade34d611df6685), [@RustyCoderX](https://github.com/RustyCoderX)).
- empty **`-g`** geometry string no longer falls through to interactive region selection ([`99ba370`](https://github.com/waycrate/wayshot/commit/99ba370aeede6c23f75a723261e01c763067ff4d), [@Gigas002](https://github.com/Gigas002)).

#### Breaking Changes

- **wayshot** and **waymirror-egl** are **GPL-3.0**; **libwayshot** stays **BSD-2-Clause** ([#311](https://github.com/waycrate/wayshot/pull/311), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** confirm licensing and redistribution obligations for anything you ship or vendor; see `LICENSE-GPL` and `LICENSE-BSD`.
- **`-g` / `--geometry`** accepts an optional **geometry string** (e.g. from slurp / `waysip -d`); a token immediately after **`-g`** is now treated as that string, not the output file ([#333](https://github.com/waycrate/wayshot/pull/333), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** if you relied on **`wayshot -g FILE`** (output path right after **`-g`**), use **`wayshot FILE -g`** instead. Invocations like **`wayshot -g --clipboard`** are unchanged.

## [1.4.6] - 2026-03-09

### libwayshot 0.7.3

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

### wayshot

#### Added

- **`--silent`** (quiet non-error output) ([#280](https://github.com/waycrate/wayshot/pull/280), [@Suryansh-Dey](https://github.com/Suryansh-Dey)).

[1.4.6]: https://github.com/waycrate/wayshot/compare/1.4.5...v1.4.6

## [1.4.3] - 2026-01-20

### libwayshot 0.7.0

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

### wayshot

#### Added

- **JPEG XL**-specific options in the config file ([#255](https://github.com/waycrate/wayshot/pull/255), [@Gigas002](https://github.com/Gigas002)).
- **PNG**-specific encoder options in the config file ([#268](https://github.com/waycrate/wayshot/pull/268), [@Gigas002](https://github.com/Gigas002)).

[1.4.3]: https://github.com/waycrate/wayshot/compare/1.4.2...v1.4.3

## [1.4.2] - 2025-12-18

### libwayshot 0.6.0

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

## [1.4.1] - 2025-12-15

### libwayshot 0.5.0

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

## [1.4.0] - 2025-12-13

### libwayshot 0.4.0

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

### wayshot

#### Added

- `clap` derive CLI: optional `[OUTPUT]`, `--log-level`, `--encoding` and kebab-case options with aliases ([#90](https://github.com/waycrate/wayshot/pull/90), [@AndreasBackx](https://github.com/AndreasBackx)).
- freeze mode before region / output selection ([#90](https://github.com/waycrate/wayshot/pull/90), [@Shinyzenith](https://github.com/Shinyzenith)).
- `--clipboard` with optional background daemon ([#91](https://github.com/waycrate/wayshot/pull/91), [@Shinyzenith](https://github.com/Shinyzenith); also [#90](https://github.com/waycrate/wayshot/pull/90)).
- WebP, AVIF, JPEG-XL ([#98](https://github.com/waycrate/wayshot/pull/98), [#141](https://github.com/waycrate/wayshot/pull/141), [#193](https://github.com/waycrate/wayshot/pull/193); [@Gigas002](https://github.com/Gigas002) in [#141](https://github.com/waycrate/wayshot/pull/141) and [#193](https://github.com/waycrate/wayshot/pull/193)).
- default filename patterns and `--timestamp` ([#93](https://github.com/waycrate/wayshot/pull/93), [@Shinyzenith](https://github.com/Shinyzenith)).
- directory as output path resolves filename inside it ([#96](https://github.com/waycrate/wayshot/pull/96), [@Shinyzenith](https://github.com/Shinyzenith)).
- TOML config and `--config` ([#154](https://github.com/waycrate/wayshot/pull/154), [@Gigas002](https://github.com/Gigas002)).
- `--file-name-format` with `~` and env expansion ([#145](https://github.com/waycrate/wayshot/pull/145), [@Gigas002](https://github.com/Gigas002)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.

#### Breaking Changes

- colored output, help text, and option renames (“friendly CLI”) ([#134](https://github.com/waycrate/wayshot/pull/134), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** update scripts and wrappers that parse `--help`, grep for old long option names, or assume plain stderr; use the current kebab-case flags and check `wayshot --help` for aliases where the old spellings still work.
- region selection uses **libwaysip** in-process instead of spawning **slurp** ([#152](https://github.com/waycrate/wayshot/pull/152), [`586ee25`](https://github.com/waycrate/wayshot/commit/586ee258f824a6fc71d796272ffa9635236cc226), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** drop expectations that `slurp` is run externally or that `-s` forwards arguments to slurp; adjust automation that wrapped or mocked slurp; rely on wayshot’s built-in selector (and libwaysip behavior) only.

#### Fixed

- `-` / stdout no longer creates an empty file in cwd ([`a5575b6`](https://github.com/waycrate/wayshot/commit/a5575b6c9c3f12426309ac0309ce6f012cf4d729), [@uncomfyhalomacro](https://github.com/uncomfyhalomacro)).
- embedded region selection on adjacent outputs ([#199](https://github.com/waycrate/wayshot/pull/199), [@Pestdoktor](https://github.com/Pestdoktor)).

[1.4.0]: https://github.com/waycrate/wayshot/compare/1.3.1...v1.4.0
[1.5.0]: https://github.com/waycrate/wayshot/compare/v1.4.6...v1.5.0
[1.6.0]: https://github.com/waycrate/wayshot/compare/v1.5.0...v1.6.0
[Unreleased]: https://github.com/waycrate/wayshot/compare/v1.7.0...HEAD
