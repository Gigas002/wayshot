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
   `default-features = false` and only the features it needs: `wayshot-app` takes
   `waycapture-wayland` with only `capture`.
4. Binaries never depend on each other; they combine through the shell:
   `wayshot -G "$(waysip)"`, `wayfreeze -- sh -c 'wayshot -G "$(waysip)"'`,
   `waypicker "$(waysip -p)"`.
5. Ports, the traits platform crates implement, live in the family's `-core`.
6. Wayland: standard protocols (`wayland`, `wp`, `xdg`, `ext`) only, with no wlr
   fallback. wayshot speaks Wayland only through `waycapture-wayland`.
7. A compositor's own API is used only where it offers no standard one, behind a feature
   named after it: KDE's `kwin` (`waycapture-kwin`, through `wayshot-app`'s and
   `wayshot`'s `kwin`).

## The graph

Arrows point from a crate to what it may depend on.

```mermaid
flowchart TD
    wayshot --> wayshot_app
    wayshot_app --> wayshot_core
    wayshot_app --> waycapture_wayland
    wayshot_app --> waycapture_core
    wayshot_app --> waycapture_kwin
    wayshot_core --> waycapture_core
```

## Who owns what

| Crate | Owns | Never |
| ----- | ---- | ----- |
| `wayshot-core` | Encoding formats and their codecs (JPEG XL: libjxl with `jxl-libjxl`, the default, or jxl-encoder with `jxl`; libjxl wins if both are on), the format from a file extension, encoder options, file name formats | IO, Wayland |
| `wayshot-app` | A capture request → frames → image → encoded bytes → `Write` | CLI, config |
| `wayshot` | CLI, config, listing, notifications; the region from `-G`; file and stdout (`--stdout`) outputs | Selection, freezing, the clipboard |

The `waycapture-*` crates live in their own repository, https://github.com/gigas002/waycapture, and come in as a git
dependency on its `master` branch (pinned by `Cargo.lock`): the graph and the table
name them, and the `crates` gate checks their use like a workspace crate's.


## Licenses

Each crate has its own license, set in its `Cargo.toml` (never inherited from the
workspace) and shipped as `LICENSE` in its folder.

- Every crate is GPL-3.0-or-later, wayshot's license; new code takes it too.
- Copyleft wins: a crate containing GPL code, or depending on a GPL library (`jpegxl-rs`),
  is GPL-3.0-or-later.

| Crate | License | From |
| ----- | ------- | ---- |
| `wayshot-core`, `wayshot-app`, `wayshot` | GPL-3.0-or-later | wayshot; `jpegxl-rs` is GPL |

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `wayshot-core` | `waycapture-core` |  | `image`, `jpegxl-rs`, `jxl-encoder` |
| `wayshot-app` | `wayshot-core`, `waycapture-core`, `waycapture-wayland`, `waycapture-kwin` |  | `image` |
| `wayshot` | `wayshot-app` | `waycapture-wayland`, `waycapture-kwin` | `clap`, `dialoguer`, `dirs`, `notify-rust`, `serde_json`, `toml`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use. **Tests also use**: what its
  `[dev-dependencies]` may add. Anything else is an error.
- **Restricted dependencies** decide a display protocol, a GPU API, a command line, a file
  format or a backend; each may appear only in the crates that list it. Every other library
  is free to use by the rules of ARCHITECTURE.md §10. The restricted libraries:
  <!-- restricted:begin -->
  `ash`, `clap`, `dialoguer`, `dirs`, `drm`, `gbm`, `gl`, `image`, `jpegxl-rs`, `jxl-encoder`, `notify-rust`, `parley`, `pipewire`, `r-egl`, `r-egl-wayland`, `serde_json`, `smithay-client-toolkit`, `toml`, `tracing-subscriber`, `vello_cpu`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-plasma`, `wayland-protocols-wlr`, `zbus`
  <!-- restricted:end -->
- The table lists what is allowed, not what is used.
- [EXCEPTIONS.toml](EXCEPTIONS.toml) lists where the code doesn't follow these rules yet;
  the gate accepts exactly those entries and fails on any it no longer needs.

**Headless first**: everything runs without a desktop session in unit tests, through pure
domain logic and ports with hand-written fakes.
