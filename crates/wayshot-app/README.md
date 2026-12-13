# wayshot-app

wayshot's use case: a screenshot request (what to capture, the cursor, the encoding) →
frames → one image → encoded bytes → a `Write`. The compositor is behind wayshot-core's
`Backend` port: `WaylandBackend` captures over `waycapture-wayland`; with `kwin`, `KWinBackend`
through KWin's ScreenShot2 (`waycapture-kwin`), the outputs listed over Wayland and no
windows; `SystemBackend` takes Wayland's and falls back to KWin's when the compositor lacks
ext-image-copy-capture; `SystemBackend::connect_for_outputs`, for listing, falls back to the
plain output list where neither captures. Tests use a hand-written fake.

It has no command line and no config: the `wayshot` binary resolves those into a
`Request`. Its features choose the encoding formats (wayshot-core's: `jpeg`, `pnm`, `qoi`,
`webp`, `avif`, `jxl`, `jxl-libjxl`; `jpeg`, `webp` and `jxl-libjxl` by default) and `kwin`.

License: GPL-3.0-or-later ([LICENSE](LICENSE)), wayshot's code.
