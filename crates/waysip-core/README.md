# waysip-core

waysip's domain, without IO: boxes (`BoxInfo` and its parser, over `waycapture-core`'s
`Position` and `Size`), colours and the overlay's `Style`, and the
selection's state machine (`Selection`), which turns pointer and key events into an area, a
point or an output (`AreaInfo`). Outputs are `waycapture-core`'s `OutputInfo`. Positions are logical pixels of the output layout; times
are the compositor's event times.

What it may depend on: [crates/README.md](../README.md).

| Module | What |
| ------ | ---- |
| `geometry` | Boxes; parsing `x,y WIDTHxHEIGHT`; re-exports `Position` and `Size` |
| `style` | `Color` (with `#rrggbbaa` parsing) and `Style` |
| `paint` | `Rect`, `paint`: fills painted in order as rectangles that don't overlap (the overlay's solid parts) |
| `selection` | `Selection`, `SelectionType`, `AreaInfo`: what each mode does with input |
| `error` | `ColorError`, `BoxInfoError` |

