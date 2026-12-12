# waypicker-app

waypicker's use case: the color of the pixel at a point, formatted. The screen is behind
waypicker-core's `PixelSource` port: `WaylandSource` captures the one logical pixel over
`waycapture-wayland` (its top-left physical pixel on a scaled output) and reads it from the
frame, with no image library; with `kwin`, `KWinSource` reads it through KWin's ScreenShot2
(`waycapture-kwin`), and `SystemSource` takes Wayland's, falling back to KWin's when the
compositor lacks ext-image-copy-capture. Tests use a hand-written fake.

License: GPL-3.0-or-later ([LICENSE](LICENSE)), wayshot's color picker.
