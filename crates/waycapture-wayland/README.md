<p align=center>
  <img src="https://git.sr.ht/~shinyzenith/wayshot/blob/main/docs/assets/wayshot.png" alt=wayshot width=60%>
  <p align=center>A native, blazing-fast 🚀🚀🚀 screenshot crate for wlroots based compositors such as sway and river.</p>

  <p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-BSD--2--Clause%20AND%20MIT-blue?style=flat-square"></a>
  <img src="https://img.shields.io/badge/cargo-v1.8.0-green?style=flat-square&logo=appveyor">
  </p>
</p>

# `waycapture-wayland`

`waycapture-wayland` holds the Wayland code the families share. Without features it
describes outputs (`output::info`, as `waycapture_core::OutputInfo`); with `capture` it
takes screenshots over `ext-image-copy-capture` through a simple API.

# Example usage

```rust
use waycapture_wayland::WayshotConnection;

let wayshot_connection = WayshotConnection::new()?;
// One frame per output, in the compositor's format: no image yet.
let shot = wayshot_connection.screenshot_all(false)?;
// waycapture-core's `image` feature makes the image; encoding it is yours.
let image = waycapture_core::compose::compose(shot.frames, shot.region, shot.max_scale)?;
```

# Optional features

The default feature is `capture`. This crate makes no images and encodes nothing:
captures come back as `waycapture_core::Frame`s. Screencasts are
[waycast-wayland](../waycast-wayland)'s.

```toml
waycapture-wayland = { version = "0.1", default-features = false, features = ["capture"] }
```

| Feature      | Default | What it enables                                                            | Extra dependencies      |
|--------------|---------|----------------------------------------------------------------------------|-------------------------|
| `capture`    | yes     | Screenshots over ext-image-copy-capture (`WayshotConnection`, `Shot`, `FrameMemory`); without it, only outputs (`output::info`, `list_outputs`), shm pools and images (`shm`) and `connect` | `memmap2`, `tracing`, `wayland-protocols-wlr` |
| `dmabuf`     | no      | GPU DMA-BUF capture via GBM/DRM                                            | `capture`, `gbm`, `drm` |
| `testing`    | no      | Private headless `sway` harness (`waycapture_wayland::testing`) for live tests     | `tempfile`              |

## Buffers to show as they are

`capture_output_buffer_shm` and `capture_output_buffer_dmabuf` capture an output into a
`CapturedBuffer`: a `wl_buffer` that is never mapped, read or converted, with the transform
to show it with (what freezing the screen attaches). The dmabuf one needs a device:
`use_compositor_dmabuf` takes the GPU the compositor names (`Ok(false)` from a software
renderer), `from_connection_with_dmabuf` a render node you choose; `dmabuf_render_node`
then names that GPU's render node, for a GPU backend reading the buffers back.
