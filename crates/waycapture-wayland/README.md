<p align=center>
  <img src="https://git.sr.ht/~shinyzenith/wayshot/blob/main/docs/assets/wayshot.png" alt=wayshot width=60%>
  <p align=center>A native, blazing-fast 🚀🚀🚀 screenshot crate for wlroots based compositors such as sway and river.</p>

  <p align="center">
  <a href="../../LICENSE-BSD"><img src="https://img.shields.io/github/license/waycrate/wayshot?style=flat-square&logo=appveyor"></a>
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
let image_buffer = wayshot_connection.screenshot_all(false)?;
```

# Optional features

The default features are `png`, `egl`, and `screencast`. To opt out or enable additional image codecs:

```toml
waycapture-wayland = { version = "1.8", default-features = false, features = ["png", "egl"] }
```

| Feature      | Default | What it enables                                                            | Extra dependencies      |
|--------------|---------|----------------------------------------------------------------------------|-------------------------|
| `capture`    | via png | Screenshots over ext-image-copy-capture (`WayshotConnection`); without it, only outputs (`output::info`) | `image`, `memmap2`, `tracing`, `wayland-protocols-wlr` |
| `png`        | yes     | PNG encoding/decoding                                                      | `capture`               |
| `jpeg`       | no      | JPEG encoding/decoding                                                     | `capture`               |
| `qoi`        | no      | QOI encoding/decoding                                                      | — (via `image`)         |
| `webp`       | no      | WebP encoding/decoding                                                     | `capture`               |
| `avif`       | no      | AVIF encoding/decoding                                                     | `capture`, `rav1e`      |
| `dmabuf`     | via egl | GPU DMA-BUF capture via GBM/DRM                                            | `capture`, `gbm`, `drm` |
| `egl`        | yes     | EGL/OpenGL GPU capture backend (DMA-BUF → EGLImage → GL texture)           | `gl`, `r-egl-wayland`   |
| `screencast` | yes     | Continuous screencast sessions (`WayshotScreenCast`)                       | `dmabuf`                |
| `testing`    | no      | Private headless `sway` harness (`waycapture_wayland::testing`) for live tests     | `tempfile`              |

## EGL capture backend

The `egl` feature enables zero-copy GPU screen capture via the EGL/OpenGL path.
When enabled, the following APIs are available:

- `WayshotConnection::capture_target_frame_eglimage` — capture to an `EGLImage`
- `WayshotConnection::capture_target_frame_eglimage_on_display` — capture to an `EGLImage` on a given `EGLDisplay`
- `WayshotConnection::bind_target_frame_to_gl_texture` — capture and bind directly to the current GL texture
- `WayshotConnection::create_screencast_with_egl` — set up a screencast session with EGL display binding
- `EGLImageGuard` — RAII wrapper that owns and destroys the `EGLImage` on drop
