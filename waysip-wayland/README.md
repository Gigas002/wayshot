# waysip-wayland

waysip's platform: everything Wayland. `Overlay` connects (or takes a connection), reads
the outputs (`OutputInfo`: name, description, place, logical and mode sizes, scale), shows
one wlr-layer-shell surface per output over shared-memory `Buffer`s that a caller-made
canvas draws on, sets the cursor (cursor-shape, or a cursor theme where it is missing), and
turns pointer, keyboard and frame callbacks into plain `Event`s. It draws nothing and knows
none of the selection's rules.

Requests that follow from an event are made when the caller takes it
(`Overlay::next_event`), so they go out in the order the caller handles events.

May depend on: `waysip-core`; restricted: `wayland-client`, `wayland-cursor`,
`wayland-protocols`, `wayland-protocols-wlr`, and with the `testing` feature
`wayland-protocols-misc` ([docs/CRATES.md](../docs/CRATES.md)).

| Module | What |
| ------ | ---- |
| `overlay` | `Overlay`: connect, outputs, show, events, present, frames, the cursor, close |
| `outputs` | `OutputInfo`; the `wl_output` and xdg-output events |
| `input` | `Event`; the seat, pointer, keyboard, frame-callback and configure events |
| `buffer` | `Buffer`: a surface's pixels in an anonymous file shared with the compositor (the crate's one `unsafe`, the map) |
| `cursor` | The crosshair or the default cursor |
| `error` | `WaylandError` |
| `testing` | (feature `testing`) The fake compositor for live tests: a private headless sway, a virtual pointer and keyboard, `grim` |

Features: `testing`, for other crates' live tests (`sway_or_skip!`).
