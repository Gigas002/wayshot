# wayshot-core

The domain layer of wayshot: the encoding formats and their codecs (PNG always; JPEG, PPM,
QOI, WebP, AVIF and JPEG XL behind features), the format from a file extension, and the
encoder settings, and the screenshot file names (`strftime` formats, the time passed in).
No IO: it turns an image into bytes and a time into a name.

JPEG XL comes from `jxl-encoder` (`jxl`) or the system libjxl (`jxl-libjxl`); with both on,
`jxl-encoder` is used.

| Feature      | Default | Format                              |
|--------------|---------|-------------------------------------|
| `jpeg`       | yes     | JPEG                                |
| `pnm`        | no      | PPM                                 |
| `qoi`        | no      | QOI                                 |
| `webp`       | yes     | WebP (lossless)                     |
| `avif`       | no      | AVIF (pulls in rav1e)               |
| `jxl`        | yes     | JPEG XL through jxl-encoder         |
| `jxl-libjxl` | no      | JPEG XL through libjxl (jpegxl-rs)  |

License: GPL-3.0-or-later ([LICENSE](LICENSE)); it is wayshot's code, and `jpegxl-rs` is GPL.
