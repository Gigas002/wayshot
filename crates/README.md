# The crates

Every crate of wayshot and waysip, what it may depend on and what it owns. **This structure is a
rule**: a change to it needs a reason, the user's agreement, and lands here first. The
template's `scripts/check_crates.py` (the `crates` gate) checks every manifest against the
table and the diagram below. The layers and why they exist are in
[ARCHITECTURE.md](../docs/ARCHITECTURE.md) §1 and §14; how they map onto this repository, its §0.

Each crate sits in `crates/<name>/`.

## The graph

Arrows point from a crate to what it may depend on. Dependencies point down only.

```mermaid
flowchart TD
    subgraph l0 [Frontend]
        wayshot[wayshot: the command line]
        waysip[waysip: the command line]
        waysip_app[waysip-app: the selection overlay]
    end
    subgraph l1 [Platform]
        waycapture_wayland[waycapture-wayland: Wayland screen capture]
        waysip_wayland[waysip-wayland]
    end
    subgraph ds [Design system]
        waysip_gui_ui[waysip-gui-ui]
    end
    subgraph l2 [Domain]
        waycapture_core[waycapture-core]
        waysip_core[waysip-core]
    end

    wayshot --> waycapture_wayland
    wayshot --> waycapture_core
    waycapture_wayland --> waycapture_core

    waysip --> waysip_app
    waysip_app --> waysip_core
    waysip_app --> waysip_gui_ui
    waysip_app --> waysip_wayland
    waysip_gui_ui --> waysip_core
    waysip_wayland --> waysip_core
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `waycapture-core` |  |  |  |
| `waycapture-wayland` | `waycapture-core` | `waycapture-wayland` | `drm`, `gbm`, `gl`, `image`, `r-egl-wayland`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `wayland-protocols-wlr` |
| `wayshot` | `waycapture-wayland`, `waycapture-core` | `waycapture-wayland` | `clap`, `clap_complete`, `clap_complete_nushell`, `dialoguer`, `dirs`, `image`, `jxl-encoder`, `notify-rust`, `serde_json`, `toml`, `tracing-subscriber` |
| `waysip-core` |  |  |  |
| `waysip-gui-ui` | `waysip-core` |  | `parley`, `vello_cpu` |
| `waysip-wayland` | `waysip-core` | `waysip-wayland` | `wayland-client`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-wlr` |
| `waysip-app` | `waysip-core`, `waysip-gui-ui`, `waysip-wayland` | `waysip-wayland` |  |
| `waysip` | `waysip-app` | `waysip-wayland` | `clap`, `clap_complete`, `clap_complete_nushell`, `image`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `clap`, `clap_complete`, `clap_complete_nushell`, `dialoguer`, `dirs`, `drm`, `gbm`, `gl`, `image`, `jxl-encoder`, `notify-rust`, `parley`, `r-egl-wayland`, `serde_json`, `toml`, `tracing-subscriber`, `vello_cpu`, `wayland-backend`, `wayland-client`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-wlr`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `waycapture-core` | Domain | Regions, embedded intersections, physical crop, 8 transforms, output scale, pixel conversion, stride extraction, resize filter planning, slurp geometry parsing, opaque alpha stripping, color formatting | IO, Wayland, image codecs, CLI, `unsafe` |
| `waycapture-wayland` | Platform (capture library) | Wayland connection, outputs, toplevels, ext-image-copy, dmabuf/GBM, EGL, screencast, layer-shell freeze; with `testing`, private headless sway harness | CLI flags, config files, clipboard, notifications |
| `wayshot` | Frontend (binary) | CLI flags, TOML config, settings resolution, logging, output formatting, encoding, notifications | Wayland capture protocol code, selection, the clipboard |
| `waysip-core` | Domain | Geometry, colours and the style, outputs as plain values, the selection's state machine | IO, Wayland, drawing |
| `waysip-gui-ui` | Design system | How the overlay looks, drawn with vello_cpu and parley from plain values: the backdrop, boxes, the selection, handles, the label, the output panel | Wayland, the selection's rules |
| `waysip-wayland` | Platform | The Wayland connection, outputs, overlay surfaces and their shared-memory buffers, the cursor, input as plain events; with `testing`, the fake compositor live tests use | drawing, the selection's rules |
| `waysip-app` | Frontend (library) | The selection overlay as a library (`WaySip`): the loop over the compositor (a port), the selector screen (state, view model, view) | Wayland protocol code, vello_cpu/parley, the selection's rules |
| `waysip` | Frontend (binary) | The command line: flags, output formatting, completions, logging, `--freeze` | Wayland protocol code, drawing |

How these crates map onto the template's layers: [ARCHITECTURE.md](../docs/ARCHITECTURE.md) §0.

**Headless first**: everything wayshot and waysip do runs without a desktop session in unit tests,
through pure domain logic and ports with hand-written fakes.

`waysip`'s `--freeze` uses the crates.io release of `libwayshot` (0.10), the old name of
`waycapture-wayland`.
