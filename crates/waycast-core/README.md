# waycast-core

The domain layer of waycast: what a stream is asked for (`StreamParams`: rate, cursor,
region) and what it gives (`StreamFormat`, with the line `waycast --print-format` prints),
when frames go out (`Pacer`, a constant rate for raw frames; `RateLimit`, a cap),
and how a frame's pixel format is named by DRM (its fourcc) and by ffmpeg (`bgr0`). No IO.

License: BSD-2-Clause ([LICENSE](LICENSE)), libwayshot's screencast.
