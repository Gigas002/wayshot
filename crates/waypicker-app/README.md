# waypicker-app

waypicker's use case: the color of the pixel at a point, formatted. The screen is behind
waypicker-core's `PixelSource` port: `WaylandSource` captures the one logical pixel over
`waycapture-wayland` (its top-left physical pixel on a scaled output) and reads it from the
frame, with no image library; tests use a hand-written fake.

License: GPL-3.0-or-later ([LICENSE](LICENSE)), wayshot's color picker.
