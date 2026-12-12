# waysip-gui-ui

waysip's design system: the selection overlay drawn with `vello_cpu` and `parley` from plain values.
It knows nothing of Wayland or of the selection's rules; the view model in waysip-app says
what goes where, and this draws it.

What it may depend on: [crates/README.md](../README.md).

| Module | What |
| ------ | ---- |
| `tokens` | The look's measures: handle radius, the label's and the panel's offsets |
| `atoms` | The backdrop, a handle, text |
| `molecules` | `Panel` (the output panel), `label_origin` and `Canvas::measure_label` (the label's place and size), and the label and a handle as `Sprite`s |
| `canvas` | `Canvas`: one output's context over its pixels, scaled to logical pixels |
