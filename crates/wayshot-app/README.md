# wayshot-app

wayshot's use case: a screenshot request (what to capture, the cursor, the encoding) →
frames → one image → encoded bytes → a `Write`. The compositor is behind wayshot-core's
`Backend` port: `WaylandBackend` captures over `waycapture-wayland`; tests use a hand-written fake.

It has no command line and no config: the `wayshot` binary resolves those into a
`Request`. Its features choose the encoding formats (wayshot-core's: `jpeg`, `pnm`, `qoi`,
`webp`, `avif`, `jxl`, `jxl-libjxl`; `jpeg`, `webp` and `jxl` by default).

License: GPL-3.0-or-later ([LICENSE](LICENSE)), wayshot's code.
