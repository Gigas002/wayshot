# The crates

Every crate, what it owns and what it may depend on. This is a rule: a change to it needs a
reason and the user's agreement, and lands here first. `scripts/check_crates.py` (the
`crates` gate) checks every manifest against it. The layers and why they exist:
[ARCHITECTURE.md](../docs/ARCHITECTURE.md) §1 and §14.

## Names

A crate is named `<family>-<layer>`; a bare `<family>` is a binary. No `lib` prefix. Each
crate sits in `crates/<name>/`.

| Suffix | Layer |
| ------ | ----- |
| `-core` | Domain: types, rules and ports; no IO |
| `-wayland`, `-kwin`, `-egl`, `-vulkan`, `-pipewire` | Platform: one system interface each |
| `-gui-ui` | Design system: drawing from plain values |
| `-app` | Use case: the library other programs embed |
| *(none)* | Binary: command line, config, output |

A family has a crate for a layer only when it has code for that layer.

## Dependency rules

1. Inside a family, dependencies point down: binary → `-app` → `-gui-ui` and platform
   crates → `-core`. A binary depends on its `-app` only.
2. Code is never duplicated. Across families, a crate may use the `waycapture` crates,
   which hold everything the families share; nothing else.
3. Everything optional sits behind a Cargo feature, and a crate depends on another with
   `default-features = false` and only the features it needs: `waysip` uses `waycapture-*`
   without any capture code.
4. Binaries never depend on each other; they combine through the shell:
   `wayshot -G "$(waysip)"`, `wayfreeze -- sh -c 'wayshot -G "$(waysip)"'`,
   `waypicker "$(waysip -p)"`.
5. Ports, the traits platform crates implement, live in the family's `-core`.
6. Wayland: standard protocols (`wayland`, `wp`, `xdg`, `ext`) only, with no wlr
   fallback. A wlr protocol is used only where no standard one exists: layer-shell
   (`wayfreeze-wayland`, `waysip-wayland`); in tests only, wlr virtual-pointer and
   virtual-keyboard-v1 from `wayland-protocols-misc` (`waysip-wayland`'s `testing`).
7. A compositor's own API is used only where it offers no standard one, behind a feature
   named after it: KDE's `kwin` (`waycapture-kwin`, and `zkde_screencast` in
   `waycast-wayland`).

## The graph

Arrows point from a crate to what it may depend on.

```mermaid
flowchart TD
    wayshot --> wayshot_app
    waypicker --> waypicker_app
    waycast --> waycast_app
    wayfreeze --> wayfreeze_app
    waysip --> waysip_app

    wayshot_app --> wayshot_core
    wayshot_app --> waycapture_wayland
    wayshot_app --> waycapture_core
    waypicker_app --> waypicker_core
    waypicker_app --> waycapture_wayland
    waypicker_app --> waycapture_core
    waycast_app --> waycast_core
    waycast_app --> waycast_wayland
    waycast_app --> waycast_egl
    waycast_app --> waycast_vulkan
    waycast_app --> waycast_pipewire
    wayfreeze_app --> wayfreeze_wayland
    wayfreeze_app --> waycapture_wayland
    waysip_app --> waysip_core
    waysip_app --> waysip_gui_ui
    waysip_app --> waysip_wayland

    waycast_wayland --> waycast_core
    waycast_wayland --> waycapture_wayland
    waycast_egl --> waycast_core
    waycast_vulkan --> waycast_core
    waycast_pipewire --> waycast_core
    waysip_gui_ui --> waysip_core
    waysip_wayland --> waysip_core
    waysip_wayland --> waycapture_wayland
    waysip_core --> waycapture_core
    wayfreeze_wayland --> waycapture_wayland
    waycapture_wayland --> waycapture_core
    waycapture_kwin --> waycapture_core
    wayshot_app --> waycapture_kwin
    waypicker_app --> waycapture_kwin
    wayfreeze_app --> waycapture_kwin

    wayshot_core --> waycapture_core
    waypicker_core --> waycapture_core
    waycast_core --> waycapture_core
```

## Who owns what

| Crate | Owns | Never |
| ----- | ---- | ----- |
| `waycapture-core` | Geometry (positions, sizes, boxes, regions), output info, transforms, scale, slurp geometry parsing; the capture port; with `image`: pixel conversion from shm formats, crop, composite, resize (`image` without codecs) | IO, Wayland, codecs |
| `waycapture-wayland` | On sctk: the connection, outputs with xdg-output, shm pools; with `capture`: toplevels, ext-image-copy-capture into shm buffers, the cursor; with `dmabuf`: dmabuf (GBM) buffers; with `testing`, a private headless sway for live tests | Encoding, GPU APIs, drawing |
| `waycapture-kwin` | The capture port on KDE: KWin's `org.kde.KWin.ScreenShot2` over D-Bus (screens, areas, the active window), the image read from its pipe. KWin answers only installed programs whose `.desktop` file has `X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2`: binaries built with `kwin` ship one | Wayland, encoding |
| `wayshot-core` | Encoding formats and their codecs (JPEG XL: libjxl with `jxl-libjxl`, the default, or jxl-encoder with `jxl`; libjxl wins if both are on), the format from a file extension, encoder options, file name formats | IO, Wayland |
| `wayshot-app` | A capture request → frames → image → encoded bytes → `Write` | CLI, config |
| `wayshot` | CLI, config, listing, notifications, completions; the region from `-G`; file and stdout (`--stdout`) outputs | Selection, freezing, the clipboard |
| `waypicker-core` | The color type, its output formats, conversions | IO, Wayland |
| `waypicker-app` | The color of the pixel at a point | CLI |
| `waypicker` | Takes the point as an argument, prints the color | Selection, freezing |
| `waycast-core` | Stream parameters (fps, region, pixel format), frame pacing, dmabuf frame descriptions, format mapping; the GPU backend and frame sink ports | IO, Wayland, GPU APIs |
| `waycast-wayland` | The continuous capture session and damage; asks for dmabufs to pass on, or shm / linear dmabufs the CPU reads directly; with `kwin`, KWin's `zkde_screencast_unstable_v1`, whose PipeWire stream is passed on as it is | GPU APIs, PipeWire |
| `waycast-egl` | The GPU backend port on EGL/GL, only where a frame needs a GPU: tiled or compressed dmabufs to read back, scaling, conversion, the cursor. An EGL display on the render node (GBM or surfaceless), GL entry points loaded through EGL | Wayland, Vulkan, GL bindings crates |
| `waycast-vulkan` | The GPU backend port on Vulkan, for the same cases as `waycast-egl` | Wayland, EGL |
| `waycast-pipewire` | The frame sink port on PipeWire: publishes a stream, passing the compositor's dmabufs through untouched | Wayland, D-Bus, GPU APIs |
| `waycast-app` | The session loop: frames from the capture session, through a GPU backend, to a sink, through a GPU backend only when a frame needs one; `egl`, `vulkan` and `pipewire` are features, `egl` and `vulkan` off by default | CLI |
| `waycast` | CLI; raw frames to stdout; with `pipewire`, `--pipewire` prints the stream's node id and streams until stopped | D-Bus, portals, video encoding |
| `wayfreeze-wayland` | One layer-shell surface per output that attaches the captured `wl_buffer` it is given as it is (dmabuf or shm); removing them unfreezes | Capturing, reading or converting pixels |
| `wayfreeze-app` | Captures every output into a `wl_buffer` (dmabuf when the compositor offers it, else shm), hands it to `wayfreeze-wayland` unconverted, runs the child, unfreezes when the child exits | CLI, `image`, pixel conversion |
| `wayfreeze` | `wayfreeze -- cmd` runs `cmd` frozen; plain `wayfreeze` freezes until killed or stdin closes and prints `ready` on stdout once frozen | Anything but freezing |
| `waysip-core` | Colours and the style, the selection's state machine, parsing boxes, over `waycapture-core`'s geometry | IO, Wayland, drawing |
| `waysip-gui-ui` | The overlay's look, drawn with `vello_cpu` and `parley` from plain values | Wayland, the selection's rules |
| `waysip-wayland` | One overlay surface per output, the cursor, input as plain events, over `waycapture-wayland`'s connection, outputs and shm pools; with `testing`, virtual-pointer input on `waycapture-wayland`'s headless sway | Drawing, the selection's rules |
| `waysip-app` | The selector as a library (`WaySip`) over the platform's ports | Wayland protocol code, drawing |
| `waysip` | CLI; prints the selected region | Freezing |

waycast keeps GPU code to a minimum: PipeWire gets the dmabufs as they are, stdout reads
shm or linear dmabufs, and a GPU backend is used only for what neither covers. Shared plain
data of `waycast-egl` and `waycast-vulkan` lives in `waycast-core`. A portal
backend drives `waycast --pipewire` from a script and passes the node id on. Each family
moves to its own repository later; the others then use `waycapture-*` from crates.io.

## Licenses

Each crate has its own license, set in its `Cargo.toml` (never inherited from the
workspace) and shipped as `LICENSE` in its folder, so it can move to its own repository.

- A crate takes the license of the code it came from: libwayshot's BSD-2-Clause, wayshot's
  GPL-3.0-or-later, waysip's MIT.
- Code under different permissive licenses in one crate: all of them, as an SPDX `AND`
  expression (`BSD-2-Clause AND MIT`), with every text shipped.
- Copyleft wins: a crate containing GPL code, or depending on a GPL library, is
  GPL-3.0-or-later.
- New code takes its family's license.

| Crate | License | From |
| ----- | ------- | ---- |
| `waycapture-core`, `waycapture-wayland` | BSD-2-Clause AND MIT | libwayshot and wayshot-core; waysip's shared geometry and Wayland code |
| `waycapture-kwin` | BSD-2-Clause | new code of the family |
| `wayshot-core`, `wayshot-app`, `wayshot` | GPL-3.0-or-later | wayshot; `jpegxl-rs` is GPL |
| `waypicker-core` | BSD-2-Clause | wayshot-core's color formatting |
| `waypicker-app`, `waypicker` | GPL-3.0-or-later | wayshot's color picker |
| `waycast-*` | BSD-2-Clause | libwayshot's screencast and EGL; new crates of the family |
| `wayfreeze-*` | BSD-2-Clause AND MIT | libwayshot's and waysip's freeze |
| `waysip-*` | MIT | waysip |

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `waycapture-core` |  |  | `image` |
| `waycapture-wayland` | `waycapture-core` | `waycapture-wayland` | `drm`, `gbm`, `smithay-client-toolkit`, `wayland-backend`, `wayland-client`, `wayland-protocols` |
| `waycapture-kwin` | `waycapture-core` | `waycapture-kwin` | `zbus` |
| `wayshot-core` | `waycapture-core` |  | `image`, `jpegxl-rs`, `jxl-encoder` |
| `wayshot-app` | `wayshot-core`, `waycapture-core`, `waycapture-wayland`, `waycapture-kwin` |  | `image` |
| `wayshot` | `wayshot-app` | `waycapture-wayland`, `waycapture-kwin` | `clap`, `clap_complete`, `clap_complete_nushell`, `dialoguer`, `dirs`, `notify-rust`, `serde_json`, `toml`, `tracing-subscriber` |
| `waypicker-core` | `waycapture-core` |  |  |
| `waypicker-app` | `waypicker-core`, `waycapture-core`, `waycapture-wayland`, `waycapture-kwin` |  |  |
| `waypicker` | `waypicker-app` | `waycapture-wayland`, `waycapture-kwin` | `clap`, `clap_complete`, `clap_complete_nushell`, `tracing-subscriber` |
| `waycast-core` | `waycapture-core` |  |  |
| `waycast-wayland` | `waycast-core`, `waycapture-wayland` | `waycapture-wayland` | `smithay-client-toolkit`, `wayland-client`, `wayland-protocols`, `wayland-protocols-plasma` |
| `waycast-egl` | `waycast-core` |  | `r-egl` |
| `waycast-vulkan` | `waycast-core` |  | `ash` |
| `waycast-pipewire` | `waycast-core` |  | `pipewire` |
| `waycast-app` | `waycast-core`, `waycast-wayland`, `waycast-egl`, `waycast-vulkan`, `waycast-pipewire` |  |  |
| `waycast` | `waycast-app` | `waycapture-wayland`, `waycapture-kwin` | `clap`, `clap_complete`, `clap_complete_nushell`, `tracing-subscriber` |
| `wayfreeze-wayland` | `waycapture-wayland` | `waycapture-wayland` | `smithay-client-toolkit`, `wayland-client`, `wayland-protocols`, `wayland-protocols-wlr` |
| `wayfreeze-app` | `wayfreeze-wayland`, `waycapture-wayland`, `waycapture-kwin` |  |  |
| `wayfreeze` | `wayfreeze-app` | `waycapture-wayland`, `waycapture-kwin` | `clap`, `clap_complete`, `clap_complete_nushell`, `tracing-subscriber` |
| `waysip-core` | `waycapture-core` |  |  |
| `waysip-gui-ui` | `waysip-core` |  | `parley`, `vello_cpu` |
| `waysip-wayland` | `waysip-core`, `waycapture-wayland` | `waysip-wayland`, `waycapture-wayland` | `smithay-client-toolkit`, `wayland-client`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-wlr` |
| `waysip-app` | `waysip-core`, `waysip-gui-ui`, `waysip-wayland` | `waysip-wayland` |  |
| `waysip` | `waysip-app` | `waysip-wayland` | `clap`, `clap_complete`, `clap_complete_nushell`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use. **Tests also use**: what its
  `[dev-dependencies]` may add. Anything else is an error.
- **Restricted dependencies** decide a display protocol, a GPU API, a command line, a file
  format or a backend; each may appear only in the crates that list it. Every other library
  is free to use by the rules of ARCHITECTURE.md §10. The restricted libraries:
  <!-- restricted:begin -->
  `ash`, `clap`, `clap_complete`, `clap_complete_nushell`, `dialoguer`, `dirs`, `drm`, `gbm`, `gl`, `image`, `jpegxl-rs`, `jxl-encoder`, `notify-rust`, `parley`, `pipewire`, `r-egl`, `r-egl-wayland`, `serde_json`, `smithay-client-toolkit`, `toml`, `tracing-subscriber`, `vello_cpu`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-plasma`, `wayland-protocols-wlr`, `zbus`
  <!-- restricted:end -->
- The table lists what is allowed, not what is used.
- [EXCEPTIONS.toml](EXCEPTIONS.toml) lists where the code doesn't follow these rules yet;
  the gate accepts exactly those entries and fails on any it no longer needs.

**Headless first**: everything runs without a desktop session in unit tests, through pure
domain logic and ports with hand-written fakes.

## Redo guide: branch `experimental/monorepo`

Everything done on this branch since `cafa476` (*chore: bump crates to 1.9.0*), in order,
and what comes next. Each step is one commit with its tests, docs (README, the man pages
until they were removed, `examples/config.toml`), a CHANGELOG line under `## [Unreleased]` and a DECISIONS.md entry;
`scripts/gates.sh` and `scripts/stress.sh 20` pass before each commit.

### Done

1. **Import waysip** (from the waysip fork's `experimental/audit`, local clone `../waysip`):
   `git checkout -b experimental/monorepo cafa476`, fetch waysip, then
   `git merge -s ours --no-commit --allow-unrelated-histories <waysip>` and
   `git read-tree --prefix=<crate>/ -u <waysip>:<crate>` for `waysip`, `libwaysip`,
   `waysip-core`, `waysip-gui-ui`, `waysip-wayland` (crate folders only). Add them to
   `[workspace] members`; in `[workspace.dependencies]` add the three waysip library crates
   (version `0.9.0`, path), `parley = "0.14"`,
   `vello_cpu = { version = "0.5", default-features = false, features = ["std", "text", "u8_pipeline"] }`,
   `wayland-protocols-misc = { version = "0.3", features = ["client"] }`. The waysip crates
   keep their own version, license, authors and repository, set in each crate; dependencies
   that clash with the workspace's stay in the crate's own manifest.
2. **wayshot selects nothing**: remove `-g`/`--geometry`, `--no-freeze`, `--color`,
   `--geometry-foreground-color`, `--geometry-background-color`; the `selector` and
   `color_picker` features with `src/selector` and `src/color_picker`; the libwaysip
   dependency; config keys `[base] freeze`, `[base] geometry_*_color`, `[geometry]` (a config
   with them exits 2 naming the key). A region comes from `wayshot -G "$(waysip)"`. Tests:
   the flags are unknown, the keys are rejected (unit and binary).
3. **No in-app clipboard**: remove `--clipboard`, `[base] clipboard`, the `clipboard` feature,
   `src/clipboard`, `wl-clipboard-rs` and its live test; notifications say "saved to" or
   "taken". Same rejection tests.
4. **Default features**: wayshot `jpeg`, `webp`, `jxl`, `logger` (`pnm`, `qoi`, `avif`,
   `completions`, `notifications` optional); waysip `logger` (`completions` optional).
5. **waysip**: remove `frame-limit` (it did nothing) and `benchmark` with `--bench`,
   `src/bench`, `WaySip::with_bench`, `Selection::with_bench`/`frame_shown`,
   `AreaInfo::timestamps_total`, and `app::run`'s diagnostics writer.
6. **Crate layout**: move every crate into `crates/`; rename `wayshot-core` →
   `waycapture-core`, `libwayshot` → `waycapture-wayland`, `libwaysip` → `waysip-app`
   (paths, `use` lines, docs; waysip's `--freeze` keeps crates.io `libwayshot` 0.10 by its
   old name). `docs/CRATES.md` becomes this file; `deploy_libwayshot.yml` →
   `deploy_waycapture.yml`, tag `v*-waycapture`.
7. **This spec**: the sections above. `crates/EXCEPTIONS.toml` lists where the code doesn't
   follow it yet; `scripts/check_crates.py` reads it (`tomllib`) and accepts exactly those
   violations, failing on any entry that matches none:

   ```toml
   missing = ["waycapture-kwin", "wayshot-core", "wayshot-app", "waypicker-core", "waypicker-app", "waypicker",
       "waycast-core", "waycast-wayland", "waycast-egl", "waycast-vulkan", "waycast-pipewire",
       "waycast-app", "waycast", "wayfreeze-wayland", "wayfreeze-app", "wayfreeze"]

   [waycapture-wayland]
   restricted = ["gl", "image", "r-egl-wayland", "wayland-protocols-wlr"]

   [wayshot]
   deps = ["waycapture-core", "waycapture-wayland"]
   restricted = ["image", "jpegxl-rs", "jxl-encoder"]

   [waysip]
   restricted = ["image"]
   ```

   ARCHITECTURE.md §0 links here instead of listing crates.
8. **`--stdout`**: stdout has its own flag; FILE is a path only, and `-` exits 2 naming
   `--stdout`. Outputs named on the command line replace the config's `[base] file` /
   `[base] stdout`: `wayshot` follows the config, `wayshot --stdout` saves no file,
   `wayshot out.png --stdout` writes both.
9. **`jxl-libjxl`**: a second JPEG XL backend, `jpegxl-rs = { version = "0.17",
   default-features = false }` over the system libjxl, beside `jxl` (jxl-encoder). With both
   on, `jxl` is used (`#[cfg(all(feature = "jxl-libjxl", not(feature = "jxl")))]`); the
   format itself is gated on either. Same `[encoding.jxl]` settings: effort 1–10 → libjxl
   speed tiers (Lightning … Glacier), distance → quality, `uses_original_profile` when
   lossless, `ThreadsRunner` for all cores. A gate and CI level `libjxl`
   (`--no-default-features --features wayshot/jxl-libjxl`), CI installs `libjxl`,
   `deny.toml` allows GPL-3.0 for `jpegxl-rs` and `jpegxl-sys`. The JXL test checks the
   JPEG XL signature (`FF 0A`, or the `JXL ` container box).
10. **Licenses**: each crate keeps its license in its own `Cargo.toml` and gets a `LICENSE`
   file in its folder (BSD text from `LICENSE-BSD`, GPL from `LICENSE-GPL`, MIT from
   waysip's `LICENSE`); the rules are in [Licenses](#licenses).
11. **smithay-client-toolkit** (was Next 1; sctk 0.21, `default-features = false`):
   `waycapture-wayland` first, then `waysip-wayland`; breaking API changes allowed. On sctk:
   the registry, outputs (xdg-output), shm pools, foreign toplevels, dmabuf feedback;
   waysip's surfaces, layer shell, seat, pointer and cursor shape. Hand-written still: the
   capture protocols (sctk has none), waysip's keyboard (sctk's needs `xkbcommon`) and the
   freeze code (Next 2 moves it to `wayfreeze-wayland`). Live tests added for output
   hot-plug and unplug, windows, and dmabuf on a headless sway on the GPU's render node
   (skipped without one). Bugs fixed on the way: toplevels lost on refresh, a `wl_shm`
   bound per shm screencast, dmabuf allocation ignoring the compositor's modifiers.
   Why each choice was made: [DECISIONS.md](../docs/DECISIONS.md), 2026-12-12.
12. **Split to this spec** (was Next 2), one family per step:
   - shared code out of `waysip-*` into `waycapture-*` (geometry and output info into
     `waycapture-core`; connection, outputs, shm pools and the headless sway harness into
     `waycapture-wayland`, capture behind `capture`); image work into `waycapture-core`
     behind `image` (`waycapture-wayland` uses no `image`);
   - `wayshot-core` (codecs, encoding, file names) and `wayshot-app` (the use case; the
     binary depends on it only);
   - `waypicker-core`, `waypicker-app` and the `waypicker` binary
     (`waypicker [-f FORMAT] [X,Y]`, the point read from stdin without one);
   - `wayfreeze-wayland`, `wayfreeze-app` and the `wayfreeze` binary: captured buffers shown
     as they are (dmabuf when the compositor names its GPU, else shm), never read or
     converted; `ready` on stdout only without a command. `waycapture-wayland`'s freeze and
     `waysip --freeze` (and waysip's frozen backdrop) removed: `wayfreeze -- waysip`;
   - `waycast-core`, `waycast-wayland` (the capture session), `waycast-pipewire` (dmabuf
     pass-through, shm as memfd buffers), `waycast-egl` (GPU read-back), `waycast-app` and
     the `waycast` binary (raw frames at a constant rate, `--print-format`, `--pipewire`);
     `waycapture-wayland`'s screencast and EGL removed;
   - every crate at version 0.1.0; three exceptions left, each naming the step that removes
     it. Bugs fixed on the way: a `wl_shm` bound per capture session, a frame lost while the
     PipeWire stream was paused. Why: [DECISIONS.md](../docs/DECISIONS.md), 2026-12-12/13.

13. **Performance** (was Next 3; numbers in the commits and DECISIONS.md, 2026-12-13):
   - capturing all outputs at once: measured, not adopted (no gain: the compositor copies
     one output after another);
   - shm formats that need no conversion are preferred (ABGR/XBGR8888, BGR888);
   - frames are cropped before they are converted;
   - waysip: a frame is a scene of solid single-pixel buffers stretched by viewports on
     subsurfaces, with the label and handles as small images (a move: 11.5 to 0.6 ms on a
     4K output); the overlay needs `wl_subcompositor`, `wp_viewporter` and
     `wp_single_pixel_buffer_manager_v1`;
   - waysip: buffers at the compositor's fractional scale;
   - waysip: canvases start blank (start 17.2 to 11.6 ms on two outputs); `-F` takes a font
     file's path and loads only it (first label 31.7 to 4.9 ms); without it the system's
     fonts are found at the first label; roundtrips measured, none to cut;
   - JPEG XL: `jxl-encoder` and `jpegxl-rs` measured; numbers in wayshot's README (since
     moved to docs/AUDIT.md §3), the default stays (since changed: libjxl, effort 3).

14. **GPU dependencies** (was Next 4): `waycast-egl` uses `r-egl` only: its twelve GL
   calls are loaded through EGL (no `gl`). `waycast-vulkan` (`ash` from git master until a
   release; `deny.toml` allows the source) imports a dmabuf with its modifier and copies it
   to host memory, on the first GPU that can or the one behind a render node; `vulkan`
   features in waycast-app and waycast. A live test reads a GPU sway's dmabuf back through
   each backend.
15. **gbm fork** (was Next 5): `gbm` from https://github.com/alterization/g (`master`,
   gbm 0.18 on `drm` 0.15): one `drm` is built. Back to crates.io `gbm` once it updates.
   Crates with git dependencies can't publish to crates.io: `waycast-vulkan` (ash) and
   `waycapture-wayland` (gbm) wait for releases.
16. **KDE** (was Next 6; `kwin` features): `waycapture-kwin` takes screenshots over
   ScreenShot2 (zbus, the image read from a pipe), with a private headless KWin
   (`kwin_wayland --virtual` on a private `dbus-daemon`) for live tests. wayshot, waypicker
   and wayfreeze fall back to it when the compositor lacks ext-image-copy-capture, outputs
   listed over Wayland (`waycapture_wayland::list_outputs`); wayfreeze uploads its images
   into shm (`freeze_images`, as ARGB/XRGB8888); waycast `--pipewire` passes on KWin's
   `zkde_screencast` node. Each binary ships `data/*.desktop` granting the interface. No
   window list on KDE. `EXCEPTIONS.toml` is empty.
17. **Audit** (was Next 7): a full audit of the workspace from b89a8de, its findings fixed
   one commit each; the results in [docs/AUDIT.md](../docs/AUDIT.md).

### Next

8. **Split the repository**: one repository per family (`waycapture`, `wayshot`,
   `waypicker`, `waycast`, `wayfreeze`, `waysip`); the others use `waycapture-*` from
   crates.io.
