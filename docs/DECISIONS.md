# Decisions

Why wayshot is the way it is. One entry per decision: dependencies above all
(ARCHITECTURE.md §10.2), but also layouts, formats and trade-offs a newcomer would
question. Newest last. When a decision is reversed, add a new entry and point the old one
to it; don't delete history.

Format:

```markdown
## <YYYY-MM-DD> <short title>

**Decision**: <what>. **Why**: <the reason, the constraint>. **Alternatives**: <what else
was considered, and why not>. **Cost**: <weight, binary size, lock-in>, if any.
```

---

## 2026-12-08 Remove `waymirror-egl` and `waymirror` example

**Decision** (the user, through the QA selector): remove the unpublished `waymirror-egl`
demo crate and the `libwayshot` `waymirror` example completely; keep `libwayshot`'s
`dmabuf`, `egl` and `screencast` library features. **Why**: `waymirror-egl` was a demo
binary that pulled in `gl_loader` (requiring a `CECILL-2.1` license exception) and
`wayland-egl`. **Alternatives**: keeping and refactoring `waymirror-egl`. **Cost**: none
for `libwayshot` or `wayshot` users.

## 2026-12-08 The rust template's rules, docs, gates and target crates

**Decision** (the user, through the QA selector): wayshot adopts the rust template's
architecture (`docs/ARCHITECTURE.md`), crate rules (`docs/CRATES.md`, checked by
`scripts/check_crates.py`), scripts, quality gates and agent docs. The crates stay at the
repository root: headless domain logic (`wayshot-core`, BSD-2-Clause), Wayland screen
capture platform (`libwayshot`, BSD-2-Clause, depending on `wayshot-core`, with a
`testing` feature for private headless sway live tests), and the CLI frontend (`wayshot`,
GPL-3.0-or-later). **Why**: compiler-enforced boundary between pure geometry/transform/pixel
logic and Wayland IO, matching `waysip` and the owner's other Rust projects, while keeping
`libwayshot`'s name and role for downstream callers. **Alternatives**: splitting out an
additional `wayshot-wayland` crate (heavy boilerplate around tightly coupled SHM/dmabuf/EGL
frame lifecycles); keeping only two crates (no compiler-enforced domain boundary).
**Cost**: publishing `wayshot-core` before `libwayshot`.

## 2026-12-08 One workspace version (`1.8.0`), template CI in Arch container

**Decision** (the user, through the QA selector): unify all workspace crates
(`wayshot-core`, `libwayshot`, `wayshot`) under one `[workspace.package]` version
(`1.8.0`, per ARCHITECTURE.md §13). Replace the check workflows with the template's build,
lint (fmt, crates, clippy ×3), test (×3 + codecov), doc, typos and deny workflows running
in `archlinux:latest` where compilation is needed; keep `deploy_libwayshot.yml` (publishing
`wayshot-core` before `libwayshot`), `deploy_wayshot.yml`, `nix.yml`, the Nix flake and the
Makefile (Nix files and `nix.yml` were dropped on 2026-12-08; see below). **Why**: strict compliance with ARCHITECTURE.md §13 and 1-to-1 parity between
`scripts/gates.sh` and CI. **Alternatives**: separate 0.x/1.x versions for `libwayshot` and
`wayshot`. **Cost**: bumps `libwayshot` from `0.10.0` to `1.8.0`.

## 2026-12-08 Keep `libwaysip` on crates.io `0.7`

**Decision** (the user, through the QA selector): `wayshot`'s `selector` feature stays on
crates.io `libwaysip = "0.7"` until `libwaysip` 0.8 is published. **Why**: keeps `wayshot`
standalone, CI-reproducible, publishable, and `cargo deny` clean (`unknown-git = deny`).
**Alternatives**: temporary local path dependency on `../waysip/libwaysip`. **Cost**:
adopting `libwaysip` 0.8's API waits for a follow-up bump after 0.8 is published.

## 2026-12-08 CLI conventions, PNG default level 3, and default Cargo features

**Decision** (the user, through the QA selector): adopt template CLI conventions (exit code
2 for bad usage and bad config files; add `--no-config`), keep default PNG compression
level 3 (3.5–4.3× faster on photos for ~3 % larger files), and keep `wayshot`'s existing
default Cargo features (all formats + `selector`, `clipboard`, `color_picker`,
`completions`, `logger`, `notifications`) while passing all three gate levels.
**Why**: consistency with `waysip` and ARCHITECTURE.md §3.3/§4.3 without breaking packagers
or `cargo install wayshot` users. **Alternatives**: dropping `avif`/`jxl` from default
features; keeping exit code 1 for bad config. **Cost**: default builds still include `avif`
(`rav1e`, which requires the `paste` RUSTSEC-2024-0436 ignore in `deny.toml`) and `jxl`.

## 2026-12-08 `unsafe` denied, not forbidden

**Decision**: the workspace denies `unsafe_code` instead of forbidding it, allowing `unsafe`
only in place with `// SAFETY:` comments where required by OS/FFI boundaries: `MmapMut` in
`libwayshot` SHM capture, EGL/GL FFI calls in `libwayshot::egl`, and `libc::fork`/`dup2`
for persistent Wayland clipboard and notification action background children in `wayshot`.
**Why**: mapping compositor shared memory, calling EGL/OpenGL C entry points, and forking a
background clipboard/notification server require `unsafe` in Rust. `wayshot-core` has zero
`unsafe` (`#![forbid(unsafe_code)]`).

## 2026-12-08 Replace `eyre` with `thiserror` error enum in `wayshot`

**Decision**: drop `eyre` from `wayshot` (binary and `build.rs`) and use a structured
`thiserror` error enum (`AppError` / `UsageError`) mapped to exit codes (`0`, `1`, `2`) in
`main.rs`, per ARCHITECTURE.md §6. **Why**: explicit, testable error variants that name
their input, fewer dependencies, and consistent exit code mapping. **Alternatives**:
keeping `eyre`. **Cost**: none.

## 2026-12-08 `deny.toml` license exceptions

**Decision**: `deny.toml` allows permissive licenses globally and grants crate-scoped
exceptions for `wayshot` (`GPL-3.0-or-later`), `jxl-encoder` and `jxl-encoder-simd`
(`AGPL-3.0-or-later`, compatible with GPL-3.0-or-later in the binary, behind the optional
`jxl` feature). Zero advisories are ignored (`rav1e` 0.8.1 switched to `pastey`, dropping
`paste` / `RUSTSEC-2024-0436`).

## 2026-12-08 Live tests start their own private headless sway (`libwayshot::testing`)

**Decision**: live compositor integration tests (`libwayshot/tests/live.rs`,
`wayshot/tests/live.rs`) start a private headless sway each (pixman, isolated
`XDG_RUNTIME_DIR`, at most one per two CPUs across test processes via lock files) through
`libwayshot`'s optional `testing` feature (`tempfile`). They replace tests that connected
to `WAYLAND_DISPLAY`; CI sets `WAYSHOT_LIVE_TESTS=1` so missing `sway` fails rather than
skipping. **Why**: tests must never touch the user's desktop session (ARCHITECTURE.md §7.3),
and `libwayshot` owns the compositor port so its test harness lives behind `testing` (§7.7).
**Alternatives**: keeping tests on `WAYLAND_DISPLAY` (screenshots the user's desktop);
`#[ignore]` (CI never runs them). **Cost**: `sway` to run live tests; skipped without.

## 2026-12-08 Drop Nix flake, packaging, and CI workflow

**Decision** (the user): remove `flake.nix`, `flake.lock`, `nix/` (`package.nix`,
`shell.nix`, `module.nix`, `INSTALL.md`), and `.github/workflows/nix.yml`. **Why**: avoids
maintaining Nix packaging, modules, and CI checks in-repo alongside upstream nixpkgs.
**Alternatives**: keeping `nix/` and `nix.yml` in-repo. **Cost**: Nix users build from
nixpkgs or Cargo directly.

## 2026-12-12 Import waysip into the wayshot workspace

**Decision** (the user): waysip's crate folders (`waysip`, `libwaysip`, `waysip-core`,
`waysip-gui-ui`, `waysip-wayland`) come in with their history through an `ours` merge of
waysip's `experimental/audit` and `git read-tree --prefix`, at the repository root beside
wayshot's crates. They keep their own version (`0.9.0`), license (MIT), authors, repository
and keywords, set in each manifest; `edition` and lints come from the workspace. The
workspace adds `waysip-core`, `waysip-gui-ui`, `waysip-wayland`, `parley`, `vello_cpu` and
`wayland-protocols-misc`. Dependencies whose waysip spelling differs from the workspace's
stay in the crate's own manifest: `libwaysip` (wayshot still uses crates.io 0.7),
`libwayshot` (waysip's `--freeze` uses crates.io 0.10), `tracing` without default features,
`wayland-protocols` and `wayland-protocols-wlr` without default features. `waysip` and
`libwaysip` lose `readme` (waysip's root README isn't imported). **Why**: one workspace
for the shared capture and selection code (crates/README.md, later). **Alternatives**: a
plain copy without history; git subtree (same result, extra tool). **Cost**: two crates
named `libwaysip` and two named `libwayshot` in `Cargo.lock` until wayshot and waysip stop
using the crates.io releases.

## 2026-12-12 wayshot selects nothing

**Decision** (the user): wayshot only captures. Interactive selection (`-g`, the selector
colours, `--no-freeze`, the `selector` and `color_picker` features, `--color`, libwaysip) and
the config keys that served it (`[base] freeze`, `[base] geometry_*_color`, `[geometry]`)
leave it; a config that still has them exits 2 naming the key. A region comes from
`wayshot -G "$(waysip)"`. **Why**: one program per job, combined through the shell
(crates/README.md, later); waysip is now in this workspace. **Alternatives**: keeping
`-g` as a wrapper around libwaysip (two ways to do one thing, and wayshot keeps a GUI
dependency). **Cost**: users of `-g` and `--color` change their bindings.

## 2026-12-12 No in-app clipboard

**Decision** (the user): wayshot no longer copies to the clipboard: `--clipboard`,
`[base] clipboard`, the `clipboard` feature, `src/clipboard` and `wl-clipboard-rs` go, with
the live test of the forked clipboard child; a config with `clipboard` exits 2 naming it.
Notifications say "saved to" or "taken". **Why**: `wl-copy` does it, and serving the
clipboard meant forking a child that outlives wayshot. **Alternatives**: keeping the
feature off by default (still code and a dependency to maintain). **Cost**: users pipe to
`wl-copy`.

## 2026-12-12 Smaller default features

**Decision** (the user): wayshot builds `jpeg`, `webp`, `jxl` and `logger` by default;
`pnm`, `qoi`, `avif`, `completions` and `notifications` are opt-in. waysip builds `logger`
by default; `completions` is opt-in. **Why**: the formats people use and logging are what
a default build needs; AVIF (rav1e), notifications (D-Bus) and completions add build time
and dependencies most users don't need. **Alternatives**: everything on by default (the
old behaviour: slow builds, large binary). **Cost**: packagers who want the rest enable it.

## 2026-12-12 waysip without `frame-limit` and `benchmark`

**Decision** (the user): remove waysip's `frame-limit` feature (it did nothing: redraws
follow the compositor's frame callbacks) and the `benchmark` feature with `--bench`,
`src/bench`, `WaySip::with_bench`, `Selection::with_bench` / `frame_shown`,
`AreaInfo::timestamps_total` and `app::run`'s diagnostics writer. **Why**: dead or
developer-only code in the public API; startup and frame times are measured with
`scripts/measure.py` instead. **Alternatives**: keeping `benchmark` off by default (still
API surface behind a feature). **Cost**: none for users; `AreaInfo` loses a field.


## 2026-12-12 Crates in `crates/`, renamed for the families

**Decision** (the user): every crate moves into `crates/`; `wayshot-core` becomes
`waycapture-core`, `libwayshot` becomes `waycapture-wayland` and `libwaysip` becomes
`waysip-app`; `docs/CRATES.md` becomes `crates/README.md`; `deploy_libwayshot.yml` becomes
`deploy_waycapture.yml`, run by `v*-waycapture` tags. waysip's `--freeze` keeps crates.io
`libwayshot` 0.10 under its old name. **Why**: crates are named `<family>-<layer>`
(crates/README.md); `waycapture` is the family every tool shares. **Alternatives**:
keeping the old names (they say "wayshot" for code waysip and others use). **Cost**: new
crate names on crates.io; dependents change their `use` lines.

## 2026-12-12 One crate spec, with exceptions

**Decision** (the user): `crates/README.md` is the spec for every family: names,
dependency rules, the graph, owners, restricted libraries, and the redo guide.
`crates/EXCEPTIONS.toml` lists where the code doesn't follow it yet (crates still
missing, dependencies and restricted libraries not yet allowed); `scripts/check_crates.py`
reads it with `tomllib`, accepts exactly those violations and fails on any entry that
matches none, so the list only shrinks. ARCHITECTURE.md §0 links there instead of listing
crates. `waycapture-wayland` also needs `wayland-protocols-wlr` there, for the layer-shell
freeze that moves to `wayfreeze-wayland`. **Why**: the target structure is written down
once and the gate measures the distance to it. **Alternatives**: changing the table step by
step as code moves (the target is then nowhere). **Cost**: an exceptions file to keep
in step.

## 2026-12-12 `--stdout`

**Decision** (the user): stdout has its own flag, `--stdout`; FILE is a path only, and `-`
exits 2 naming `--stdout`. Outputs named on the command line replace the config's
`[base] file` / `[base] stdout`: `wayshot` follows the config, `wayshot --stdout` saves no
file, `wayshot out.png --stdout` writes both. **Why**: `-` could not be a file name, and
"FILE or stdout" could not ask for both. **Alternatives**: keeping `-` as an alias
(two spellings, and a file named `-` stays impossible). **Cost**: scripts using `wayshot -`
change to `--stdout`.

## 2026-12-12 `jxl-libjxl`: a second JPEG XL backend

**Decision** (the user): `jpegxl-rs = { version = "0.17", default-features = false }` over
the system libjxl, behind wayshot's `jxl-libjxl` feature, beside `jxl` (jxl-encoder). With
both on, `jxl` is used; the format itself is gated on either. The same `[encoding.jxl]`
settings apply: effort 1–10 picks libjxl's speed tier (Lightning … Glacier), distance is
its quality, lossless also keeps the original profile, and a `ThreadsRunner` uses every
core. A gate and CI level `libjxl` builds it alone; CI installs `libjxl`; `deny.toml`
allows GPL-3.0 for `jpegxl-rs` and `jpegxl-sys` (wayshot is GPL-3.0-or-later already).
**Why**: packagers who ship libjxl get the reference encoder without a second JPEG XL
implementation. **Alternatives**: libjxl only (a system dependency for every build);
jxl-encoder only (no choice). **Cost**: a GPL dependency and libjxl at build and run time
when enabled.

## 2026-12-12 A license per crate

**Decision** (the user): each crate sets its license in its own `Cargo.toml`, never
inherited, and ships it as `LICENSE` in its folder: BSD text from `LICENSE-BSD`, GPL from
`LICENSE-GPL`, MIT from waysip's `LICENSE`. The rules are in crates/README.md's Licenses
section. `waycapture-core` and `waycapture-wayland` hold only libwayshot's and wayshot-core's
code today, so they stay `BSD-2-Clause`; they become `BSD-2-Clause AND MIT`, shipping both
texts, in the commit that moves waysip's shared code into them. **Why**: each family moves
to its own repository later and must carry its license. **Alternatives**: one license at
the root (wrong once crates are published or split). **Cost**: a license file per crate.

## 2026-12-12 smithay-client-toolkit for the Wayland crates

**Decision** (the user, crates/README.md Next 1): `smithay-client-toolkit = { version =
"0.21", default-features = false }` (released 2026-07-23, MIT) under the `*-wayland`
crates, replacing hand-written registry, output and shm code; no sctk features added.
Settled with the user: `waycapture-wayland` first (connection → outputs → shm pools →
capture), then `waysip-wayland`; breaking public API changes are allowed; acceptance is
the existing live tests plus new output-hotplug live tests. The freeze (layer-shell) code
was left to my judgment: it stays on raw wayland-client, since Next 2 moves it out of
`waycapture-wayland` into `wayfreeze-wayland`, where it is rewritten anyway.
**Why**: sctk keeps outputs current (hotplug), and removes protocol bookkeeping we would
otherwise keep and test ourselves. **Alternatives**: keep raw wayland-client (more code,
no hotplug). **Cost**: one dependency tree (with no features, sctk still pulls
wayland-cursor, wayland-csd-frame, cursor-icon, xkeysym, log and
wayland-protocols-experimental).

## 2026-12-12 sctk in waysip-wayland: outputs, and what stays hand-written

**Decision** (mine, within the user's Next 1): `waysip-wayland`'s outputs come from sctk's
`OutputState`. Its xdg-outputs belong to sctk, which has no way to destroy them, so
`Overlay::close` leaves them bound until the connection closes (as it already left the
outputs and the seat); the overlay itself still goes off screen at once. An output
unplugged mid-selection keeps its index and last description, so surface indices stay
valid. The keyboard stays hand-written: sctk's keyboard module needs its `xkbcommon`
feature, and Next 1 adds no sctk features; waysip only needs evdev key codes.
`OutputInfo::logical_name` and `logical_description` are gone: xdg-output's name and
description are deprecated since v3 and equal `wl_output`'s, and sctk keeps one of each.
**Why**: the same output bookkeeping as waycapture-wayland, from one library.
**Alternatives**: keep the hand-written registry and xdg-output code (more code to test).
**Cost**: two xdg-output objects per output outlive the overlay on a kept connection.

## 2026-12-12 waysip-wayland's layer surfaces on sctk: configures acked on arrival

**Decision** (mine, within Next 1): `waysip-wayland`'s surfaces and layer surfaces are
sctk's, and sctk acks a layer surface's configure when it dispatches it, before the caller
takes the event. waysip made every request when the caller took the event; acks are now the
one exception, documented in the crate. **Why**: the ack only promises that the next commit
applies that configure; waysip already committed its old buffer after an ack while the
compositor held the new one, so the window where an older-size buffer can follow an ack
merely starts earlier. The live tests (configure, resize, hot-plug, unplug) pass unchanged.
**Alternatives**: keep the hand-written layer-shell code to keep the strict order.
**Cost**: the order guarantee has an exception.


## 2026-12-12 Next 2 (split to the spec): what the user settled

**Decision** (the user, QA selector, crates/README.md Next 2):
- Next 2 ends with three `EXCEPTIONS.toml` entries left, each naming the step that removes
  it: `waycapture-kwin` missing (Next 5), `gl` and `r-egl-wayland` in the EGL code (Next 4)
  and `waycast-vulkan` missing (added only if needed).
- `waypicker [-f plain|hex|hexalpha|rgb|rgba|hsl] [X,Y]`: the old `wayshot --color`
  formats; the point comes from the argument, or from stdin without one
  (`waysip -p | waypicker`).
- `waycast-pipewire` passes dmabufs through untouched and, when the compositor offers only
  shm, publishes the shm frames as PipeWire memfd buffers, never converted.
- waypicker, wayfreeze and waycast get a README and `--help`; no man pages or completions.
- Every crate is version 0.1.0, wayshot and waysip included, although crates.io has
  wayshot 1.7.1 and waysip 0.7.0: publishing isn't planned for now.
- The family keeps the name `waycast` though crates.io's `waycast` is an unrelated crate.
- The deploy workflows are left as they are (the repository is split later), though
  `deploy_wayshot.yml` publishes only `wayshot`.
**Why**: the user's answers.
**Cost**: `cargo install wayshot` / `waysip` keep installing the published 1.7.1 / 0.7.0;
`deploy_wayshot.yml` can't release until it publishes `wayshot-core` and `wayshot-app`
first; waycast needs another crates.io name before it is ever published.

## 2026-12-12 One headless sway harness, either family's live-test variable

**Decision** (mine, within Next 2): waysip-wayland's `testing` keeps only what waysip adds
(output layouts, `grim`, virtual input, as the `SwayExt` trait) over
`waycapture_wayland::testing::Sway`. The shared harness treats sway as required when
`WAYSHOT_LIVE_TESTS=1` or `WAYSIP_LIVE_TESTS=1`. **Why**: one harness, as the spec asks,
without changing the variables CI and each crate's docs already use. **Alternatives**: one
new family-neutral variable (CI, docs and habits change for no gain). **Cost**: a family
added later appends its variable to `live_tests_required`.


## 2026-12-13 `--encoding` lists wayshot-core's formats through a clap value parser

**Decision** (mine, within Next 2): `EncodingFormat` lives in `wayshot-core`, which may not
use `clap`, so it no longer derives `ValueEnum`. It gains `EncodingFormat::ALL` and
`as_str`, and wayshot's CLI builds `--encoding`'s values from them with a
`PossibleValuesParser`, keeping each format's help line itself. **Why**: the crate rules
keep `clap` in the binary; `--help` and the completions stay byte for byte the same
(checked against the previous build). **Alternatives**: a mirror enum in the CLI (two
lists to keep in step); a `clap` feature in wayshot-core (breaks the rule). **Cost**: a new
format adds its help line in `cli`.

## 2026-12-13 wayfreeze prints `ready` only when it runs no command

**Decision** (the user, QA selector, step D of Next 2): `wayfreeze -- cmd` freezes, runs
`cmd` and prints nothing of its own; plain `wayfreeze` freezes until it is killed or its
stdin closes, and prints `ready` on stdout once frozen. **Why**: the child inherits
stdout, so a `ready` line would corrupt its output (`wayshot --stdout`, waysip's geometry);
with a command, its start is the signal. Non-error output never goes to stderr.
**Alternatives**: `ready` on stderr (non-error output on stderr); never print it (nothing
for a script that isn't wayfreeze's child); always on stdout (corrupts the child's
output). **Cost**: one more mode to build and test.

## 2026-12-13 waycast's command line

**Decision** (the user, QA selector, step E of Next 2): `waycast [-o OUTPUT] [--fps N] [-c]
[-G REGION] [--print-format] [--pipewire]`. Streaming writes only bare frames on stdout and
nothing else; `--print-format` prints `WIDTHxHEIGHT PIX_FMT FPS` on stdout (ffmpeg's pixel
format names, such as `1280x720 bgr0 60`) and exits. Frames come at a constant `--fps`,
the last one repeated while the screen doesn't change. A frame size change mid-stream is
an error. With `-G`, stdout gets the region's rows cropped on the CPU and PipeWire gets a
crop meta over the untouched buffer. **Why**: non-error output never goes to stderr; raw
frames carry no timestamps, so `ffmpeg -f rawvideo -framerate N` needs a constant rate;
ffmpeg is the main consumer of raw frames; `-G` is the spec's region parameter.
**Alternatives**: the format line once on stderr (non-error output on stderr); frames only
on damage (wrong playback speed); DRM fourcc names (mapped by hand); no region.
**Cost**: scripts run `waycast --print-format` before streaming; an idle screen still
costs a frame copy per tick.

## 2026-12-13 waycast's PipeWire sink and EGL backend

**Decision** (mine, within step E of Next 2):
- `waycast-pipewire` uses `pipewire` 0.10 (pipewire-rs, MIT, the maintained bindings) with
  `v0_3_34` for `pw_stream_trigger_process`. A thread of its own owns the main loop, the
  stream and the buffers' fds; the sink talks to it over channels, so no `Rc` crosses
  threads. The stream drives the graph and sends each frame from its process callback
  (queued before the trigger, a driver's buffer never reached the consumer). Its buffers
  are the capture session's own (`ALLOC_BUFFERS`); metas: a header (timestamp) and the
  crop.
- `waycast-egl` uses `r-egl` directly (its `static` feature), not `r-egl-wayland`: the
  display is on the GPU (`EGL_EXT_platform_device`, else Mesa's surfaceless platform), so
  no Wayland display is needed. Its EXCEPTIONS entry is `gl` alone (Next 4), not `gl` and
  `r-egl-wayland`. With several GPUs it takes the first device; matching the compositor's
  render node is Next 4's.
- The waycast crates use `rustix` (unrestricted) for polling the Wayland fd, memfds and
  timestamps.
**Why**: no PipeWire object is `Send`; a stream whose buffers are the session's is
what passes dmabufs through untouched; the read-back needs no window system.
**Alternatives**: `pw_thread_loop` (unsafe in pipewire-rs 0.10, shares `Rc`s across
threads); copying frames into PipeWire's own buffers (a copy per frame); keeping
`r-egl-wayland` (a Wayland display only to reach the GPU).
**Cost**: one thread per stream; frames wait for the next graph cycle.

## 2026-12-13 waycast streams 30 frames a second by default

**Decision** (mine, within step E of Next 2): `--fps` defaults to 30. **Why**: raw frames
of a 1920x1080 output at 60 a second are about 500 MB/s through a pipe; 30 is the common
screen-recording rate. **Alternatives**: 60 (smoother, twice the bandwidth). **Cost**: a
user who wants 60 says so.

## 2026-12-13 At most two GPU-rendered sways run at once in live tests

**Decision** (the user's, QA selector): the test harness serializes GPU sways through
machine-wide lock files (`GPU_SLOTS` = 2), on top of the one-sway-per-two-CPUs slots.
**Why**: a stress run starting about 100 GPU sways at once crashed the NVIDIA GPU
(`NV_ERR_RESET_REQUIRED`, a reboot to recover). **Alternatives**: stress without GPU tests
(no flakiness check for them); no change (the crash can recur). **Cost**: GPU tests queue,
so stress runs take a few minutes longer.

## 2026-12-13 The rest of the plan: order, fonts, Vulkan, a JPEG XL benchmark, an audit

**Decision** (the user's, QA selector and their message): the `gbm` fork (now Next 5)
comes before KDE (now Next 6); a full audit (Next 7) ends the work before the split.
waysip gets a `font` config key (a family name or a path) that loads only that font;
without it the default font is found lazily. `waycast-vulkan` is built on `ash` from git
(Next 4), although EGL already reads back GPU frames. `jxl-encoder` and `jpegxl-rs` are
benchmarked; the numbers are recorded and the default encoder stays. **Why**: the user's
priorities. **Alternatives** asked: font config only / lazy loading only; leaving
`waycast-vulkan` missing; switching the JPEG XL default on the numbers. **Cost**: a git
dependency (`waycast-vulkan` can't be published until an `ash` release).

## 2026-12-13 Capturing all outputs at once: measured, not adopted

**Decision** (mine, Next 3): `capture_frames` keeps capturing one output after another.
**Why**: a version with one event queue per output (every session asked for its
constraints, then every frame captured, then all awaited) made no difference on a
private headless sway, 1920x1080 outputs, `screenshot_all` (`scripts/measure.py`):
1 output 78.3 → 78.2 ms (5 shots), 4 outputs pixman 121.1 → 120.4 ms, 4 outputs GPU
104.9 → 103.4 ms; per shot 24.8 → 24.4 ms. The time is the compositor copying pixels on
its one thread, which overlapping requests can't shorten. **Alternatives**: keep it for
compositors that hold a capture until the output's next vblank (not measurable here).
**Cost**: none; it can come back with numbers from such a compositor.

## 2026-12-13 waysip's overlay needs viewporter, single-pixel buffers and subsurfaces

**Decision** (mine, Next 3): the overlay binds `wl_subcompositor`, `wp_viewporter` and
`wp_single_pixel_buffer_manager_v1`, and fails to start without them, as it does without
layer shell. Buffers are shown at the output's logical size by a viewport (no
`wl_surface.set_buffer_scale`), and a frame of the selection is solid rectangles on
subsurfaces plus small images (label, handles). **Why**: moving a selection then moves
subsurfaces instead of repainting it on the CPU (10.7 ms a move for a near-full 4K
selection before). Every compositor with wlr-layer-shell that waysip runs on (wlroots
0.16+, KWin, Hyprland, niri, COSMIC) has all three. **Alternatives**: keep the CPU path as
a fallback (two ways to draw a frame to test and keep alike). **Cost**: a compositor with
layer shell but without them can't run waysip.

## 2026-12-13 waysip's fractional scale, and scenes in whole logical pixels

**Decision** (mine, Next 3): the overlay binds `wp_fractional_scale_manager_v1` when the
compositor has it and draws each canvas at the surface's preferred scale (buffer size =
logical size x scale, rounded, shown by the viewport); without it, the output's integer
scale. A canvas made again (new size or scale) is made at once, the old buffer destroyed
when the compositor releases it, and `Event::Redraw` asks the caller to draw again. A
scene's rectangles are rounded to whole logical pixels (subsurface positions and viewport
destinations are integers), and the handles are sprites drawn over the scene, so a
translucent border colour now shows under a handle instead of being replaced by it.
**Why**: the plan's Next 3 item; integer scale 2 on a 1.5 output drew 78 % more pixels
and was scaled down blurry. **Alternatives**: wait for the old buffer's release before
making a new one (the compositor keeps an attached buffer, so that never came: the
resize case had that bug). **Cost**: a selection edge sits on a logical pixel, so at
scale 1.5 it moves in steps of 1.5 output pixels.

## 2026-12-13 waysip's "font config key" is `-F`, which takes a path

**Decision** (mine, applying the user's QA answer "config font + lazy default"): waysip
has no config file, so the font key is its existing `-F` option (and
`WaySip::with_font_name`): a family name as before, or a font file's path, told apart by
a `/`. A path loads that file alone into its own font collection (no system font
discovery); a path that isn't a file is a usage error naming it, and a file that can't
be parsed falls back to the system's sans-serif. Without a path the system's fonts are
found when the first label is drawn (as before: they were already lazy). **Why**: the
plan's Next 3 item; finding the system's fonts is the slowest part of waysip's start
(31.7 ms for the first label here, 1494 fonts; 4.9 ms from one file). **Alternatives**:
add a config file to waysip for one key (a new file format to document and load);
a separate `--font-file` flag (two flags for one setting). **Cost**: a family name with a
`/` in it can't be named (none is known).

## 2026-12-13 JPEG XL: jxl-encoder against libjxl, measured; the default stays

**Decision** (the user's, QA selector: measure, record, keep the default): `jxl`
(jxl-encoder 0.3) stays the default JPEG XL encoder; `jxl-libjxl` (jpegxl-rs 0.17 over
the system libjxl 0.13) stays the option. **Numbers**: three 1920x1080 screenshots of
terminals (code, a coloured git log, two windows; 487 KiB as grim's PNG files) encoded one after
another, per run (`scripts/measure.py`, 10 runs, 5 at effort 9; wall time including about
20 ms of PNG decoding; libjxl runs on all cores, jxl-encoder on one), with peak memory and
the three files' total size:

| Mode, effort | jxl-encoder | libjxl (jpegxl-rs) |
| ------------ | ----------- | ------------------ |
| lossy 1 | 303 ms, 114 MB, 852 KiB | 183 ms, 110 MB, 602 KiB |
| lossy 3 | 388 ms, 114 MB, 521 KiB | 188 ms, 110 MB, 525 KiB |
| lossy 7 (default) | 2.21 s, 202 MB, 186 KiB | 593 ms, 176 MB, 502 KiB |
| lossy 9 | 5.99 s, 659 MB, 167 KiB | 7.91 s, 628 MB, 352 KiB |
| lossless 1 | 370 ms, 112 MB, 3005 KiB | 40 ms, 22 MB, 931 KiB |
| lossless 3 | 515 ms, 160 MB, 1307 KiB | 307 ms, 127 MB, 992 KiB |
| lossless 7 | 9.15 s, 603 MB, 194 KiB | 608 ms, 139 MB, 644 KiB |
| lossless 9 | 116 s, 682 MB, 176 KiB | 4.57 s, 167 MB, 550 KiB |

Every lossless file decoded (`djxl`) to the screenshot exactly; lossy PSNR on the git log
at effort 7: jxl-encoder 46.7 dB, libjxl 37.6 dB. **Why** keep it: at the default (lossy,
effort 7) jxl-encoder's files are 2.7 times smaller and closer to the screenshot, at 0.7 s
a screenshot against 0.2 s, and it needs no system library. libjxl is far faster at
lossless and at low efforts. **Cost**: a lossless screenshot at effort 7 or more takes
seconds with jxl-encoder (3 s at 7, 39 s at 9): `jxl-libjxl` is the build for that.

## 2026-12-13 waysip's roundtrips: measured, none cut

**Decision** (mine, Next 3): waysip's start keeps its roundtrips. **Why**: connecting
takes three (`wl_display.sync`: the registry, the outputs, and the queue's first) and
0.2 ms on a local sway; showing the overlay and the first frame took the rest, and that is
what was cut (canvases start blank: 17.2 to 11.6 ms on two outputs; a font file instead of
the system's fonts: 31.7 to 4.9 ms for the first label). **Alternatives**: binding the
globals without the registry roundtrip (not possible: their names come from it).
**Cost**: none.

## 2026-12-13 waycast-egl loads its GL calls itself

**Decision** (mine, Next 4): `waycast-egl` drops the `gl` crate and loads the twelve
OpenGL ES 2 entry points its read-back makes through `eglGetProcAddress` into a table of
its own (the `gl` module), with the eight constants they take. **Why**: the plan's Next 4
("r-egl only"); the guide said one GL call, the read-back makes twelve (textures,
framebuffers, `glReadPixels`), all as small to declare as the one. A live test on a GPU
sway now reads a dmabuf back through EGL (there was none). **Alternatives**: keep `gl`
(a generated binding of all of GL for twelve calls). **Cost**: the signatures are ours
to keep right (checked by that test).

## 2026-12-13 waycast-vulkan: on ash master, imports dmabufs, copies to host memory

**Decision** (the user's to build it on `ash` from git; the rest mine, Next 4):
`waycast-vulkan` depends on `ash = { version = "0.38.0", git = ash-rs/ash, branch =
"master" }` (features `loaded`, `std`, `debug`; the version is the one master declares, so
cargo-deny doesn't take the git dependency for a wildcard; `deny.toml` allows the source).
`VulkanBackend` asks for Vulkan 1.2 and a device with `VK_KHR_external_memory_fd`,
`VK_EXT_external_memory_dma_buf`, `VK_EXT_image_drm_format_modifier` and
`VK_EXT_queue_family_foreign`; it imports a one-plane 8-bit RGB dmabuf as an image with its
explicit modifier, takes it from the foreign queue, copies the crop into host-visible
memory and swaps BGRA to RGBA on the CPU. `new()` takes the first such GPU;
`for_render_node(path)` the one behind a render node (`VK_EXT_physical_device_drm`), as
the buffers must be read on the GPU that made them (this machine has two). With both
`egl` and `vulkan` on, waycast uses EGL. A live test reads a GPU sway's dmabuf back through
each. **Why**: ash's last release (0.38, 2024) predates Vulkan 1.4 headers; the plan
builds Vulkan anyway, although EGL already reads back. **Alternatives**: a GPU blit to
RGBA (a second image and a render or blit pass, for a swap the CPU does in one loop);
multi-plane formats (none of waycast's capture formats has two planes). **Cost**: a git
dependency: neither `waycast-vulkan` nor anything depending on it publishes to crates.io
until an `ash` release.

## 2026-12-13 gbm from the alterization/g fork

**Decision** (the user's plan, Next 5): `gbm = { version = "0.18.0", git =
alterization/g, branch = "master" }` (gbm 0.18.0 with `drm` 0.15, its commit of
2026-11-23); `deny.toml` allows the source. **Why**: crates.io `gbm` 0.18 depends on
`drm` 0.14 while waycapture-wayland uses `drm` 0.15, so two `drm` versions were built;
now `Cargo.lock` has one. Back to crates.io `gbm` once it releases on `drm` 0.15.
**Cost**: a git dependency: waycapture-wayland (and what depends on it) can't publish to
crates.io until then.

## 2026-12-13 waycapture-kwin: blocking zbus, raw images from a pipe, a headless KWin

**Decision** (mine, Next 6, within the plan's ScreenShot2 over zbus): `zbus` 5 with
`blocking-api` and `async-io` (no tokio: the capture port is synchronous, one call a
screenshot). Each call passes a pipe with `native-resolution` and `include-cursor`; a
thread reads the pipe while KWin answers, as a full screen is larger than a pipe's buffer.
KWin's 32-bit `QImage` formats (RGB32/ARGB32 = XRGB/ARGB8888, RGBX/RGBA8888 =
XBGR/ABGR8888) map to the frame formats of the same bytes; others are an error naming the
number. The live tests start their own `dbus-daemon` (a config without service activation)
and `kwin_wayland --virtual` in a temp runtime dir, one per two CPUs as sway's;
`WAYSHOT_KWIN_TESTS=1` makes a missing KWin fail (separate from `WAYSHOT_LIVE_TESTS`, as
KWin isn't on every machine with sway). **Observed**: KWin 6.8.4 headless answered a
caller without a `.desktop` file; the grant is shipped anyway, as the plan says (not
tried on a real Plasma session, which the rules keep me from touching).
**Alternatives**: the XDG screenshot portal (a dialog per capture; not the plan);
`tokio` (a runtime for one blocking call).

## 2026-12-13 wayshot on KDE: Wayland first, KWin when its capture is missing

**Decision** (mine, Next 6): wayshot-app's `SystemBackend` connects over Wayland and,
built with `kwin`, falls back to `KWinBackend` only when binding ext-image-copy-capture
fails (KWin 6.8 has none); if KWin isn't reachable either, the Wayland error is reported.
`KWinBackend` lists outputs over Wayland (`waycapture_wayland::list_outputs`, xdg-output),
maps a region to `CaptureArea`, an output to `CaptureScreen`, everything to
`CaptureWorkspace` and a toplevel identifier to `CaptureWindow`'s handle; it lists no
windows (KWin offers no ext-foreign-toplevel-list). The `.desktop` file is
`crates/wayshot/data/wayshot.desktop`, installed by `make install FEATURES=kwin`.
**Why**: a compositor that later gains the standard protocol is used through it (rule 7
of crates/README.md); one binary works on both. **Alternatives**: picking by
`XDG_CURRENT_DESKTOP` (an environment guess, wrong in nested sessions). **Verified**: the
real `wayshot` binary on a private headless KWin 6.8.4 lists `Virtual-0` and captures an
output, an area and everything at their sizes.

## 2026-12-13 waypicker on KDE: as wayshot

**Decision** (mine, Next 6): waypicker-app's `SystemSource` falls back to `KWinSource`
(a 1x1 `CaptureArea` at native resolution, its top-left pixel read) exactly as wayshot's
`SystemBackend` does. **Verified**: the `waypicker` binary on a headless KWin 6.8.4 prints
`#000000` for the empty screen: that proves the path and the read, not colors (a headless
KWin shows no window for the test to color; the color conversion is the one the Wayland
tests check).

## 2026-12-13 wayfreeze on KDE: screenshots uploaded into shared memory

**Decision** (the plan's upload; the rest mine, Next 6): `Frozen::connect` falls back, as
wayshot's backend does, to `Frozen::freeze_kwin` when binding ext-image-copy-capture fails
and KWin answers: one `CaptureScreen` per output listed over Wayland, each image given to
`wayfreeze_wayland::freeze_images`, which copies it into a pool and shows it upright,
viewported to the output's logical size. Uploads use ARGB or XRGB8888 only, red and blue
swapped for KWin's RGBX/RGBA images: wl_shm requires only those two, and KWin 6.8.4 refused
its own screenshots' XBGR8888. **Verified**: on sway, a red image uploaded as XBGR8888 shows
red on both outputs (scales 1 and 2) until unfrozen; on a headless KWin, the `wayfreeze`
binary freezes, runs a command and holds a freeze until stdin closes. Not verified: that
KWin shows the uploaded image (its headless screen and screenshot are both black).

## 2026-12-13 waycast on KDE: KWin's screencast node, passed on

**Decision** (the plan's pass-through; the rest mine, Next 6): with `kwin`, when binding
ext-image-copy-capture fails and `--pipewire` is given, waycast binds
`zkde_screencast_unstable_v1` (versions 1 to 4; `wayland-protocols-plasma` 0.3.12, client
only), asks for `stream_output` (`-o`, else the first output) or, from version 3,
`stream_region` (`-G`, at the highest output scale), the pointer embedded with `-c`, else
hidden; prints the node KWin names and waits until KWin closes the stream. `--fps` is
unused (KWin paces its stream); raw frames and `--print-format` still need
ext-image-copy-capture. `data/waycast.desktop` has
`X-KDE-Wayland-Interfaces=zkde_screencast_unstable_v1`, KWin's grant for restricted Wayland
interfaces. **Verified**: on a headless KWin 6.8.4 with a private PipeWire daemon, the
node waycast prints for an output and for a region is one of the daemon's nodes. Not
verified: frames from it (the waycast-pipewire consumer test needs a format GStreamer
negotiates; see the GStreamer finding of Next 2).

## 2026-12-13 Correction: KWin's screencast frames weren't consumed

The entry above ("waycast on KDE") ends with "see the GStreamer finding of Next 2", which
this log doesn't hold. What is true: no frame was taken from KWin's node. A manual
`gst-launch-1.0 pipewiresrc path=NODE` got none within 10 seconds, as `pipewiresrc` isn't
linked without a session manager (waycast's own PipeWire test links ports with `pw-link`);
that test wasn't extended to KWin.

## 2026-12-13 KWin and sway live tests share one slot pool

**Decision** (mine): the KWin harness takes sway's `live-slot-N` lock files instead of
its own `kwin-slot-N`, both counting one slot per two CPUs. **Why**: with two pools, twice
as many compositors ran at once; `scripts/stress.sh 20` then failed 15 of 860 runs, all in
waycast's `shared_memory_frames_reach_a_pipewire_consumer` timing out waiting (10 s) for
GStreamer's port: tests that ran 1-2 s took 90-130 s. The slot pool is the harnesses'
load limit; it must count every compositor. Gates and stress were green before KWin tests
existed (20 x 37 binaries).

## 2026-12-13 The audit's open questions (docs/AUDIT.md §8)

**Decisions** (the user's, in a QA after the audit):

- **waycast uses the compositor's GPU.** The EGL and Vulkan backends will open the render
  node the compositor names (linux-dmabuf feedback), exposed from `WayshotConnection`,
  instead of the first GPU that imports dmabufs. **Why**: on a machine with two GPUs the
  first one can be the wrong one; the user preferred correctness over a `--gpu` override
  or a documented limitation.
- **`-G` is clipped to the bounding box of all outputs.** A region across monitors and
  the gaps between monitors stay as before; only the part outside every output (always
  transparent) is cut. **Why**: a hand-typed `-G '0,0 60000x60000'` allocated ~14 GB;
  grim clips the same way. Trade-off accepted: a region hanging off the desktop's edge
  comes out smaller than asked.
- **No cap on waycast's `--fps`.** **Why**: the user asks for it explicitly; high rates are
  legitimate for testing, and nothing breaks.
- **`--list-outputs` falls back to `list_outputs`.** Listing stays on the capture
  connection; only when ext-image-copy-capture is missing does wayshot list through
  `waycapture_wayland::list_outputs` (plain outputs). **Why**: the user wanted it as a
  fallback, not a second path for every compositor.
- **Next 8 (splitting the repository) waits** until these are done and the branch is
  reviewed and pushed.

## 2026-12-13 libjxl by default, lossy effort 3; the old repository's leftovers go

**Decisions** (the user's, in a QA):

- **JPEG XL defaults to libjxl** (jpegxl-rs): the default features list `jxl-libjxl`
  instead of `jxl`, and with both on, libjxl is used. The feature names stay. This
  supersedes "keep defaults" in the JPEG XL benchmark entry above. **Why**: in the
  benchmark (now in docs/AUDIT.md), libjxl is several times faster at every lossy effort.
  Cost: a default build needs the system libjxl (`pkg-config`); the deploy workflow
  installs it.
- **The JPEG XL default is lossy at effort 3**, distance 1.0: 188 ms and 525 KiB for three
  1080p screenshots with libjxl, against 593 ms and 502 KiB at effort 7.
- **The man pages go**, with scdoc and `build.rs`: no reference beyond `--help` and
  `examples/config.toml`.
- **The Makefile goes**; the README gives the manual install of the `.desktop` files that
  the `kwin` builds need.
- **CONTRIBUTING.md, CODE_OF_CONDUCT.md and `.envrc` go**, and so do the README's packaging
  badges, portal integration, installation, support and thanks sections, and the
  `completions` feature in wayshot and waysip.

**Decision** (mine): the gates' `libjxl` level becomes `jxl-encoder`
(`--no-default-features --features wayshot/jxl`), in CI too. **Why**: with libjxl the
default, the default level covers it; the extra level must now cover the encoder that is
no longer on by default, or jxl-encoder would go untested.
