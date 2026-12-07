# The crates

Every crate of waysip, what it may depend on and what it owns. **This structure is a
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
    subgraph l0 [Frontends]
        waysip[waysip: the command line]
        libwaysip[libwaysip: the selection overlay]
    end
    subgraph l1 [Platform]
        waysip_wayland[waysip-wayland]
    end
    subgraph l2 [Design system]
        waysip_gui_ui[waysip-gui-ui]
    end
    subgraph l3 [Domain]
        waysip_core[waysip-core]
    end

    waysip --> libwaysip
    libwaysip --> waysip_core
    libwaysip --> waysip_gui_ui
    libwaysip --> waysip_wayland
    waysip_gui_ui --> waysip_core
    waysip_wayland --> waysip_core
```

## The rules

<!-- crates:begin -->
| Crate | Depends on | Tests also use | Restricted dependencies |
| ----- | ---------- | -------------- | ----------------------- |
| `waysip-core` |  |  |  |
| `waysip-gui-ui` | `waysip-core` |  | `cairo-rs`, `pango`, `pangocairo` |
| `waysip-wayland` | `waysip-core` | `waysip-wayland` | `wayland-client`, `wayland-cursor`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-wlr` |
| `libwaysip` | `waysip-core`, `waysip-gui-ui`, `waysip-wayland` | `waysip-wayland` |  |
| `waysip` | `libwaysip` | `waysip-wayland` | `clap`, `clap_complete`, `clap_complete_nushell`, `image`, `libwayshot`, `tracing-subscriber` |
<!-- crates:end -->

- **Depends on**: the workspace crates a crate may use; **Tests also use**: the workspace
  crates and restricted libraries its tests may add (`[dev-dependencies]`: a live test
  driving a compositor or a bus). Anything else is an error.
- **Restricted dependencies** are the libraries that decide a terminal, a toolkit, a
  display protocol, a command line, a file format or a backend. Each may appear only in the
  crates that list it; every other library is free to use by the rules of ARCHITECTURE.md
  §10. The restricted libraries:
  <!-- restricted:begin -->
  `cairo-rs`, `clap`, `clap_complete`, `clap_complete_nushell`, `crossterm`, `dirs`, `image`, `libwayshot`, `pango`, `pangocairo`, `ratatui`, `serde_json`, `toml`, `tracing-subscriber`, `wayland-client`, `wayland-cursor`, `wayland-protocols`, `wayland-protocols-misc`, `wayland-protocols-wlr`
  <!-- restricted:end -->
- A table lists what is **allowed**, not what is used: an edge can be added here before
  its first use.

## Who owns what

| Crate | Layer | Owns | Never |
| ----- | ----- | ---- | ----- |
| `waysip-core` | Domain | Geometry, colours and the style, outputs as plain values, the selection's state machine | IO, Wayland, drawing |
| `waysip-gui-ui` | Design system | How the overlay looks, drawn on a cairo canvas from plain values: the backdrop, boxes, the selection, handles, the label, the output panel | Wayland, the selection's rules |
| `waysip-wayland` | Platform | The Wayland connection, outputs, overlay surfaces and their shared-memory buffers, the cursor, input as plain events; with `testing`, the fake compositor live tests use | drawing, the selection's rules |
| `libwaysip` | Frontend (library) | The selection overlay as a library (`WaySip`): the loop over the compositor (a port), the selector screen (state, view model, view) | Wayland protocol code, cairo, the selection's rules |
| `waysip` | Frontend (binary) | The command line: flags, output formatting, completions, logging, `--freeze` | Wayland protocol code, drawing |

The target, where the domain, the platform and the look are crates of their own, is in
[ARCHITECTURE.md](ARCHITECTURE.md) §0 and docs/PLAN.md.

**Headless first**: everything waysip does runs without a UI, so every frontend and the
tests share it and behave the same; a frontend only reads input and draws.
