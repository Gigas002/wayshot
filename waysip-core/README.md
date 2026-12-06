# waysip-core

waysip's domain, without IO: geometry (`Position`, `Size`, `BoxInfo` and its parser),
colours and the overlay's `Style`, outputs as plain values (`ScreenInfo`), and the
selection's state machine (`Selection`), which turns pointer and key events into an area, a
point or an output (`AreaInfo`). Positions are logical pixels of the output layout; times
are the compositor's event times.

May depend on: no workspace crate, no restricted library ([docs/CRATES.md](../docs/CRATES.md)).

| Module | What |
| ------ | ---- |
| `geometry` | Points, sizes, boxes; parsing `x,y WIDTHxHEIGHT` |
| `style` | `Color` (with `#rrggbbaa` parsing) and `Style` |
| `output` | `ScreenInfo`: an output's name, description, place and sizes |
| `selection` | `Selection`, `SelectionType`, `AreaInfo`: what each mode does with input |
| `error` | `ColorError`, `BoxInfoError` |

Features: `benchmark` records the compositor's frame times in `AreaInfo`.
