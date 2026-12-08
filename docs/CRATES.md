# The crates

Every crate of wayshot, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first. The
template's `scripts/check_crates.py` (the `crates` gate) checks every manifest against the
table and the diagram below. The layers and why they exist are in
[ARCHITECTURE.md](ARCHITECTURE.md) §1 and §14; how they map onto this repository, its §0.

The crates sit at the repository root, each in the folder of its name, not in
`crates/`.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph l0 [Frontend]
        wayshot[wayshot: the command line]
    end
    subgraph l1 [Platform]
        libwayshot[libwayshot: Wayland screen capture]
    end
    subgraph l2 [Domain]
        wayshot_core[wayshot-core]
    end

    wayshot --> libwayshot
    wayshot --> wayshot_core
    libwayshot --> wayshot_core
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `wayshot-core` |  |  |  |
| `libwayshot` | `wayshot-core` | `libwayshot` | `drm`, `gbm`, `gl`, `image`, `r-egl-wayland`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `wayland-protocols-wlr` |
| `wayshot` | `libwayshot`, `wayshot-core` | `libwayshot` | `clap`, `clap_complete`, `clap_complete_nushell`, `dialoguer`, `dirs`, `image`, `jxl-encoder`, `libwaysip`, `notify-rust`, `serde_json`, `toml`, `tracing-subscriber`, `wl-clipboard-rs` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `clap`, `clap_complete`, `clap_complete_nushell`, `dialoguer`, `dirs`, `drm`, `gbm`, `gl`, `image`, `jxl-encoder`, `libwaysip`, `notify-rust`, `r-egl-wayland`, `serde_json`, `toml`, `tracing-subscriber`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `wayland-protocols-wlr`, `wl-clipboard-rs`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `wayshot-core` | Domain | Regions, embedded intersections, physical crop, 8 transforms, output scale, pixel conversion, stride extraction, resize filter planning, slurp geometry parsing, opaque alpha stripping, color formatting | IO, Wayland, image codecs, CLI, `unsafe` |
| `libwayshot` | Platform (capture library) | Wayland connection, outputs, toplevels, ext-image-copy, wlr-screencopy, dmabuf/GBM, EGL, screencast, layer-shell freeze; with `testing`, private headless sway harness | CLI flags, config files, clipboard, notifications |
| `wayshot` | Frontend (binary) | CLI flags, TOML config, settings resolution, logging, output formatting, encoding, clipboard, notifications, interactive selection | Wayland capture protocol code |

How these crates map onto the template's layers: [ARCHITECTURE.md](ARCHITECTURE.md) §0.

**Headless first**: everything wayshot does runs without a desktop session in unit tests,
through pure domain logic and ports with hand-written fakes.
