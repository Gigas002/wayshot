# wayshot-core

The domain layer of wayshot: the encoding formats and their codecs (PNG always; JPEG, PPM,
QOI, WebP, AVIF and JPEG XL behind features), the format from a file extension, and the
encoder settings, and the screenshot file names (`strftime` formats, the time passed in).
No IO: it turns an image into bytes and a time into a name.

It holds the family's port, `Backend` (the outputs, the open windows, a `Target` captured
as one image), which `wayshot-app`'s `WaylandBackend` implements.

JPEG XL comes from the system libjxl (`jxl-libjxl`, the default) or `jxl-encoder` (`jxl`);
with both on, libjxl is used.

| Feature      | Default | Format                              |
|--------------|---------|-------------------------------------|
| `png`        | yes     | PNG (always built in; only a name)  |
| `jpeg`       | no      | JPEG                                |
| `pnm`        | no      | PPM                                 |
| `qoi`        | no      | QOI                                 |
| `webp`       | no      | WebP (lossless)                     |
| `avif`       | no      | AVIF (pulls in rav1e)               |
| `jxl`        | no      | JPEG XL through jxl-encoder         |
| `jxl-libjxl` | yes     | JPEG XL through libjxl (jpegxl-rs)  |

License: GPL-3.0-or-later ([LICENSE](LICENSE)); it is wayshot's code, and `jpegxl-rs` is GPL.
