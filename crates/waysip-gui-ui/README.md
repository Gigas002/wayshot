# waysip-gui-ui

waysip's design system: the selection overlay drawn with `vello_cpu` and `parley` from plain values.
It knows nothing of Wayland or of the selection's rules; the view model in waysip-app says
what goes where, and this draws it.

May depend on: `waysip-core`; restricted: `vello_cpu`, `parley`
([docs/CRATES.md](../../docs/CRATES.md)).

| Module | What |
| ------ | ---- |
| `tokens` | The look's measures: handle radius, border margin, the label's and the panel's offsets |
| `atoms` | The backdrop (plain or a frozen screenshot), a box, the selection's rectangle, a handle, text |
| `molecules` | `Frame` (a frame of the selection: backdrop, boxes, rectangle, handles, label) and `Panel` (the output panel) |
| `canvas` | `Canvas`: one output's context over its pixels, scaled to logical pixels |
