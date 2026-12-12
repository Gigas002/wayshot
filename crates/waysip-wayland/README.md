# waysip-wayland

waysip's platform: everything Wayland. `Overlay` connects (or takes a connection), reads
the outputs (`OutputInfo`: name, description, place, logical and mode sizes, scale), shows
one wlr-layer-shell surface per output, either over a shared-memory `Buffer` that a
caller-made canvas draws on or as a `Scene` (solid rectangles and small images on
subsurfaces, put together by the compositor), draws buffers at the scale the compositor
prefers (fractional-scale, else the output's integer scale), says with `Event::Redraw`
when a canvas is new (first shown, or made again at a new size or scale), sets the cursor (cursor-shape, or a cursor theme where it is missing), and turns pointer,
keyboard and frame callbacks into plain `Event`s. It draws nothing and knows
none of the selection's rules.

Requests that follow from an event are made when the caller takes it
(`Overlay::next_event`), so they go out in the order the caller handles events.

What it may depend on: [crates/README.md](../README.md).

| Module | What |
| ------ | ---- |
| `overlay` | `Overlay`: connect, outputs, show, events, present (a canvas or a scene), frames, the cursor, close |
| `scene` | `Scene`, `Solid`, `Image`: single-pixel buffers stretched by viewports and images, each on a subsurface taking no input |
| `outputs` | The `wl_output` and xdg-output events, described by `waycapture-wayland`'s `output::info` |
| `input` | `Event`; the seat, pointer, keyboard, frame-callback and configure events |
| `buffer` | `Buffer`: a surface's pixels in an anonymous file shared with the compositor (the crate's one `unsafe`, the map) |
| `cursor` | The crosshair or the default cursor |
| `error` | `WaylandError` |
| `testing` | (feature `testing`) Additions to `waycapture-wayland`'s headless sway for live tests: output layouts, a virtual pointer and keyboard, `grim` (`SwayExt`) |

Features: `testing`, for other crates' live tests (`sway_or_skip!`).
