# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- waycast-egl: `EglBackend::for_render_node`, on the GPU behind a DRM node
  (EGL_EXT_device_drm), and `render_node`, the GPU a backend is on.
- waycapture-wayland: `WayshotConnection::dmabuf_render_node`, the render node of the GPU
  the connection's dmabufs are on (the compositor's, or the one given).
- waycast: `kwin` feature, `--pipewire` on KDE passes on KWin's own screencast
  (`zkde_screencast_unstable_v1`, of an output or a region): its PipeWire node id;
  waycast-wayland's `KWinStream`; `data/waycast.desktop` grants the interface.
- wayfreeze: `kwin` feature, freezing on KDE on KWin's ScreenShot2 images, uploaded into
  shared memory, when the compositor lacks ext-image-copy-capture; `data/wayfreeze.desktop`
  grants it.
- wayfreeze-wayland: `freeze_images` freezes outputs on images the CPU has, uploaded into
  shared memory (waycapture-wayland's `shm::Image`).
- waypicker: `kwin` feature, pixels on KDE through KWin's ScreenShot2 when the compositor
  lacks ext-image-copy-capture, with `data/waypicker.desktop` granting it.
- wayshot: `kwin` feature, capture on KDE through KWin's ScreenShot2 when the compositor
  lacks ext-image-copy-capture (wayshot-app's `KWinBackend` and `SystemBackend`);
  `make install FEATURES=kwin` installs a `.desktop` file granting ScreenShot2.
- waycapture-wayland: `list_outputs` lists the outputs and their place in the layout
  without the capture protocols, for KDE, where capture goes through ScreenShot2.
- waycapture-kwin: screenshots on KDE through KWin's ScreenShot2 over D-Bus (screens, areas,
  windows, the workspace), read raw from a pipe; with `testing`, a private headless KWin.
- waycast-vulkan: `VulkanBackend`, a GPU backend on Vulkan (`ash` from git) that imports a
  dmabuf with its DRM format modifier and copies it into host memory; on the first GPU
  that can, or the one behind a render node. waycast-app and waycast have a `vulkan`
  feature (EGL first when both are on).
- waycast-app re-exports `DmabufLayout`, which `GpuBackend::read_back` takes.
- README: JPEG XL encoders compared (`jxl` against `jxl-libjxl`): time, memory and size at
  efforts 1, 3, 7 and 9, lossy and lossless.
- waysip `-F` takes a font file's path (a name with a `/`) as well as a family: that file is
  the only font loaded, instead of finding every system font (first label 31.7 to 4.9 ms).
  A path that isn't a file is an error naming it. Without `-F` path, the system's fonts
  are still found only when the first label is drawn.
- waysip draws at the compositor's preferred fractional scale (`wp_fractional_scale_v1`,
  when there): a 1.5 output gets a buffer of its own pixels instead of one at scale 2
  scaled down. `Overlay::show`'s canvas maker and `Canvas` take the scale as `f64`, and
  `Event::Redraw` says a canvas was made again.
- waysip-wayland: `Overlay::present_scene` shows a `Scene` (solid rectangles on single-pixel
  buffers and small images, each on a subsurface) instead of the canvas. The overlay now
  needs `wl_subcompositor`, `wp_viewporter` and `wp_single_pixel_buffer_manager_v1`, and
  shows buffers through a viewport; `Overlay::present` takes `&mut self`.
- waysip-gui-ui: `sprite::label` and `sprite::handle` draw the size label and a corner
  handle into images of their own (`Sprite`); `Canvas::bytes`.
- waysip-core: `paint`, solid rectangles painted in order (each replacing what is under it)
  as rectangles that don't overlap, and `Rect`.
- `wayfreeze`, a new binary, and `wayfreeze-app`: `wayfreeze -- cmd` freezes every output on
  its own capture (dmabuf on the compositor's GPU, else shm, never converted), runs `cmd`
  and exits with its status; plain `wayfreeze` prints `ready` once frozen and holds the
  freeze until it is killed or its stdin closes.

- New crate `wayfreeze-wayland` (BSD-2-Clause AND MIT): `freeze` shows each output's
  `CapturedBuffer` (dmabuf or shm) as it is on a layer-shell overlay, sized by
  `wp_viewporter`; dropping the `Freeze` or `unfreeze` takes them away.
  waycapture-wayland's `output::core_transform_to_wl` is public for it.

- waycapture-wayland: `capture_output_buffer_shm` / `capture_output_buffer_dmabuf` capture an
  output into an unread `CapturedBuffer` (`wl_buffer`, transform), and
  `use_compositor_dmabuf` takes the GPU the compositor names for dmabuf captures.
- waycapture-wayland: `allocate_dmabuf_buffer` allocates a `DmabufBuffer` (GPU memory with
  a `wl_buffer` over all its planes, its fds and layout) to capture into again and again.

- `waycast`, a new binary: `waycast [-o OUTPUT] [--fps N] [-c] [-G GEOMETRY]
  [--print-format] [--pipewire]` streams an output as raw frames on stdout at a constant
  rate (`--print-format` says what they are, in ffmpeg's terms), or with `--pipewire` as a
  PipeWire stream whose node id it prints, the compositor's dmabufs passed through.
- `waypicker`, a new binary: `waypicker [-f plain|hex|hexalpha|rgb|rgba|hsl] [X,Y]` prints
  the color of the pixel at a point, taken from the argument or from stdin
  (`waysip -p | waypicker -f hex`); it replaces wayshot's removed `--color`.


- waycapture-core: `Frame` (a captured buffer in the compositor's format, its transform,
  crop and place in the layout, over any memory) and `Frame::into_pixels`, which reads it
  upright, cropped and packed as `Pixels`.
- waycapture-core `image` feature (`image` without codecs): `Frame::into_image`,
  `Pixels::into_image`, `compose::scale_up` and `compose::compose`, which turns frames into
  one image of a region, scaling lower-scale outputs up and leaving gaps transparent.
- waycapture-wayland `testing`: `Sway::window` opens a mapped xdg-shell window in the private
  sway, for live tests of the toplevel list and toplevel capture.
- waycapture-wayland `testing`: `Sway::start_gpu` and `sway_gpu_or_skip!` start a private
  sway that renders with `gles2` on the first render node (`testing::render_node`), so live
  tests reach dmabuf capture; without a render node (CI runners) they skip.
- Imported waysip (`waysip`, `libwaysip`, `waysip-core`, `waysip-gui-ui`, `waysip-wayland`)
  with its history into the workspace; its crates keep their own version, license and authors.
- wayshot: `jxl-libjxl`, a second JPEG XL backend over the system libjxl (jpegxl-rs), with the
  same `[encoding.jxl]` settings; `jxl` (jxl-encoder) is used when both are on.
- Every crate ships its own `LICENSE` (BSD-2-Clause for `waycapture-*`, GPL-3.0-or-later for
  `wayshot`, MIT for `waysip-*`) and sets its license in its own `Cargo.toml`.

### Changed

- JPEG XL's default effort is 3 (was 7), still lossy at distance 1.0: three 1080p
  screenshots take 188 ms instead of 593 ms with libjxl, files 5 % larger.
- JPEG XL is encoded with the system libjxl (jpegxl-rs) by default: the default features
  list `jxl-libjxl` instead of `jxl`, and with both on, libjxl is used. A default build
  needs libjxl. The `libjxl` gate level is now `jxl-encoder`.
- `-G` regions are clipped to the bounding box of all outputs: a part beyond every
  output is left out (`-G '0,0 60000x60000'` allocated ~14 GB); gaps between outputs stay.
- waycapture-wayland's `gbm` is the fork https://github.com/alterization/g (gbm 0.18 on
  `drm` 0.15): one `drm` is built instead of two.
- waycast-egl loads its OpenGL ES calls through EGL and no longer depends on `gl`.
- waysip starts faster: canvases start blank instead of painted (the first frame shows the
  backdrop as a scene), `Event::Redraw` also comes when a surface first shows, and frame
  callbacks go on a part of the scene the compositor shows. Two 1080p outputs: 17.2 to
  11.6 ms to the first frame, peak memory 20.9 to 5.4 MB.
- waysip shows a frame of the selection as solid rectangles on subsurfaces with the label
  and handles as small images, instead of repainting it on the CPU: a move costs about
  0.6 ms whatever the selection's size (a near-full selection on a 4K output took 11.5 ms).
- waycapture-core's `Frame::into_pixels` crops and turns a frame before converting it, so
  only the pixels kept are converted (`wayshot -G` on a small region: about 5x faster to
  read), and leaves the frame's memory as it is. New: `converted_color`.
- waycapture-wayland captures in a shm format already in the image's byte order
  (XBGR/ABGR8888, BGR888) when the compositor offers one, skipping the conversion (about
  1 ms a 1080p output); otherwise the first convertible one, as before.
- Every crate is version 0.1.0, wayshot and the waysip crates included (they share the
  workspace's version).
- waycapture-wayland's test harness runs at most `GPU_SLOTS` (2) GPU-rendered sways at
  once across test processes.

- New crate `waypicker-core` (BSD-2-Clause): the color module leaves waycapture-core as
  `Color` (`hsl`, `format`) and `ColorOutput` (named `plain`, `hex`, `hexalpha`, `rgb`,
  `rgba`, `hsl`), with `parse_point` (`X,Y` or `X,Y WxH`) and the `PixelSource` port.
  waycapture-core no longer has `ColorOutput`, `format_pixel` or `rgb_to_hsl`.
- New crate `waypicker-app` (GPL-3.0-or-later): `pick` (the color at a point, formatted)
  over the `PixelSource` port, and `WaylandSource`, which captures the one logical pixel
  and reads it from the frame without an image library.
- New crate `waycast-core` (BSD-2-Clause): waycast's domain: the pixel formats' DRM
  fourccs and ffmpeg names, and `StreamParams` / `StreamFormat` (with the
  `--print-format` line), `Pacer` (a constant frame rate), `RateLimit` (a cap), the
  buffer layouts (`BufferLayout`), `buffer_crop` (a region on the unrotated buffer) and
  the `FrameSink` and `GpuBackend` ports.
- New crate `waycast-wayland` (BSD-2-Clause): a continuous `ext-image-copy-capture-v1`
  `Session` on an output: the compositor's buffer `Constraints`, shm (memfd) or dmabuf
  buffers to capture into, and frame after frame with its damage.
- New crate `waycast-pipewire` (BSD-2-Clause): `PipeWireSink`, the `FrameSink` on
  PipeWire. It publishes a video stream (it drives the graph) whose buffers are the capture
  session's own: dmabufs go through untouched with their DRM modifier, shm goes out as
  memfd buffers, each with a timestamp and the region's crop meta. With `testing`, a
  private PipeWire daemon and a test consumer.
- New crate `waycast-egl` (BSD-2-Clause): `EglBackend`, the `GpuBackend` on EGL and
  OpenGL ES 2. It reads back a dmabuf the CPU can't read as it is into RGBA rows, on an EGL
  display on the GPU itself (no Wayland display).
- New crate `waycast-app` (BSD-2-Clause): `stream` runs a capture session on an output
  into a sink, paced as the sink wants; `RawSink` writes raw frames at a constant rate (the
  last one repeated while nothing changes); `raw_stream_format` describes them. Features:
  `dmabuf` and `pipewire` (default), `egl`.
- waycast-wayland: `Session::capturing`, and re-exports of the connection and outputs.
- waycapture-wayland: `WayshotConnection::wl_shm`, the connection's `wl_shm`; capture
  sessions use it instead of binding their own.

- New crate `wayshot-core`: wayshot's encoding formats, their codecs and encoder settings
  move there from the binary (its `jpeg`, `pnm`, `qoi`, `webp`, `avif`, `jxl` and
  `jxl-libjxl` features turn on wayshot-core's). `--help` and completions are unchanged.
- wayshot-core's `PngSettings` take its own `PngCompressionType` and `PngFilterType`
  (with `from_name`), so its callers need no `image` codec types.
- Screenshot file names (`strftime` formats, `DEFAULT_FILE_NAME_FORMAT`) move to
  wayshot-core's `file_name`, which takes the time as an argument.
- New crate `wayshot-app`: the screenshot use case (a `Request` of a `Target`, the cursor
  and the encoding → frames → image → encoded bytes, `screenshot` / `write_screenshot`)
  behind wayshot-core's `Backend` port, with its `WaylandBackend`. The wayshot binary keeps the
  command line, the interactive choosers, files, stdout and notifications.
- The wayshot binary depends on wayshot-app only, which re-exports what it needs
  (`parse_slurp_geometry`, `LogicalRegion`, `CaptureError`, wayshot-core's encoding and
  file names); it no longer depends on `image`.

- waycapture-wayland makes no images: `screenshot`, `screenshot_all`, `screenshot_outputs`
  and `screenshot_freeze` return a `Shot` (frames, region, scale) and
  `screenshot_single_output` / `screenshot_toplevel` a `waycapture_core::Frame` over
  `FrameMemory`; `waycapture_core::compose` (feature `image`) makes the image.
  `capture_frame_copies` is `capture_frames`; `FrameCopy`, `FrameData`, the `image`
  dependency and the `png`, `jpeg`, `qoi`, `webp` and `avif` features are gone (the
  default features are `capture`, `egl`, `screencast`). wayshot composes the image itself.

- waycapture-core: `Position` is generic (`Position<f64>` for a pointer between pixels;
  `i32` stays the default) and `Size` converts from a tuple. waysip-core uses both instead
  of its own `Position` and `Size`, whose `T` defaulted to `i32` (`Size` now defaults to
  `u32`).
- waycapture-core: `OutputInfo` describes an output as plain values (name, description,
  transform, integer scale, mode size, logical region; `pixel_scale` for the fractional
  ratio). waycapture-wayland's `OutputInfo` is now `Output { wl_output, info }`,
  `ToOutputInfo` is `ToOutput` (`.output()`), and `output::info_from_parts` / `output::info`
  build the description from what the compositor sent.
- waycapture-wayland: screenshots sit behind a new `capture` feature (on through `png`,
  the codec features and `dmabuf`); without features the crate only describes outputs, for
  crates that capture nothing. The `testing` harness reads outputs through
  smithay-client-toolkit (`testing::outputs`); `Sway::wayshot` needs `capture`.
- waysip: outputs are `waycapture-core`'s `OutputInfo` (described by `waycapture-wayland`'s
  `output::info`): `ScreenInfo` and waysip-wayland's `OutputInfo { screen, scale }` are
  gone; logical and mode sizes are `u32`.
- One slurp geometry tokenizer for both families: waycapture-core's `split_slurp_geometry`
  (with `SlurpParts`). wayshot's `-G` still takes whole pixels and no label; waysip's boxes
  still take floats and ignore a label. waysip-core's `BoxInfoError::InvalidBoxCoordsString`
  and `InvalidBoxSizeString` are now `BoxInfoError::Syntax`, so a malformed `waysip -b`
  line reads like `Invalid box: invalid geometry: expected 'x,y', got 'not'`.
- waycapture-wayland (no features needed): `shm::Layout` and `shm::Pool` make shared memory
  for `wl_buffer`s, and `connect` / `globals::missing` reach the compositor; waycapture's
  owned frame pools and waysip-wayland's surface buffers and connection use them. A frame
  whose byte size doesn't fit wl_shm's `i32` is now `Error::BufferTooSmall` up front.
- waysip-wayland `testing` runs on waycapture-wayland's headless sway: its own `Sway` is gone
  (re-exported from `waycapture_wayland::testing`), `testing::start` adds the `grim` check,
  and `screenshot`, `wait_for_change` and `input` come from the `SwayExt` trait. The shared
  harness requires sway when `WAYSHOT_LIVE_TESTS=1` or `WAYSIP_LIVE_TESTS=1`
  (`testing::live_tests_required`).
- waycapture-core and waycapture-wayland are `BSD-2-Clause AND MIT`, shipping both texts in
  their `LICENSE`, now that they hold waysip's shared geometry and Wayland code.
- waycapture-wayland: outputs come from smithay-client-toolkit's `OutputState` on one
  long-lived registry queue, so `refresh_outputs` sees outputs plugged in or unplugged since
  the connection opened. Without `zxdg_output_manager_v1` v3 the connection now fails with
  `Error::ProtocolNotFound` instead of `Error::Bind`.
- waycapture-wayland: the shared memory it captures into is a smithay-client-toolkit
  `RawPool` (memfd, pool and mapping) instead of its own `shm_open` code. Breaking:
  `FrameGuard::shm_pool` is a method, no longer a field. Captures into a caller's fd are
  unchanged.
- waycapture-wayland: dmabuf capture buffers are made through smithay-client-toolkit's
  `DmabufState` (linux-dmabuf v3 to v5, bound with the connection). Without linux-dmabuf,
  `from_connection_with_dmabuf` and `try_init_dmabuf` fail with `Error::ProtocolNotFound`
  naming `zwp_linux_dmabuf_v1` instead of `Error::Bind`.
- waysip-wayland: outputs come from smithay-client-toolkit's `OutputState`. An output
  unplugged while the overlay shows keeps its index and last description. `Overlay::close`
  no longer destroys the xdg-outputs: they stay bound, with the outputs, until the
  connection closes.
- waysip-wayland: a surface's pixels are a smithay-client-toolkit `RawPool` instead of its
  own memfd and mapping; `memmap2` is no longer a dependency, and `rustix` only of the
  `testing` feature.
- waysip-wayland: surfaces, frame callbacks and layer surfaces are smithay-client-toolkit's
  (`CompositorState`, `LayerShell`); a layer surface's configure is now acked as it arrives
  rather than when the caller takes it.
- waysip-wayland: the seat, pointer and cursor shape are smithay-client-toolkit's
  (`SeatState`, `PointerHandler`, `CursorShapeManager`); the keyboard stays hand-written,
  reading evdev codes without xkbcommon.
- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Every crate moved into `crates/`.
- `wayshot-core` is renamed `waycapture-core` (`use waycapture_core::…`).
- `libwayshot` is renamed `waycapture-wayland` (`use waycapture_wayland::…`).
- `libwaysip` is renamed `waysip-app` (`use waysip_app::…`).
- The crate rules moved from `docs/CRATES.md` to `crates/README.md`.
- `deploy_libwayshot.yml` is `deploy_waycapture.yml`, run by `v*-waycapture` tags.
- `crates/README.md` is the crate spec for every family (`waycapture`, `wayshot`, `waypicker`,
  `waycast`, `wayfreeze`, `waysip`); `crates/EXCEPTIONS.toml` lists where the code doesn't
  follow it yet, and the `crates` gate accepts exactly those.
- wayshot's default features are `jpeg`, `webp`, `jxl` and `logger`; `pnm`, `qoi`, `avif`,
  `completions` and `notifications` are opt-in.
- waysip's default features are `logger`; `completions` is opt-in.

### Removed

- The `completions` feature (`--completions <SHELL>`) of wayshot and waysip, with
  `clap_complete` and `clap_complete_nushell`; `--completions` is now an unknown flag (exit 2).
- The READMEs' badges (wayshot's and waycapture-wayland's) and the README's portal integration, installation, support and
  thanks sections.
- CONTRIBUTING.md, CODE_OF_CONDUCT.md and `.envrc` (direnv for a Nix flake that is gone),
  left from the old repository.
- The Makefile: build with cargo; the README shows how to install the `.desktop` files that
  `kwin` builds need.
- The man pages (`wayshot(1)`, `wayshot(5)`, `wayshot(7)`), their scdoc build script and
  the `crates/wayshot/docs` link: `wayshot --help` and `examples/config.toml` remain.
- waysip-gui-ui: `Frame`, `Label` and `Canvas::draw_frame`, the CPU-drawn frame of the
  selection, with `tokens::border_margin` and drawing over a canvas's earlier pixels.
- waycapture-wayland's screencast and EGL: the `screencast` and `egl` features
  (`WayshotScreenCast`, `create_screencast_with_*`, `capture_target_frame_eglimage*`,
  `bind_target_frame_to_gl_texture`, `EGLImageGuard`, the EGL errors) and its `gl` and
  `r-egl-wayland` dependencies. Streams are `waycast-wayland`'s, GPU read-back
  `waycast-egl`'s. Its default features are now `capture` alone (`dmabuf` is opt-in).

- The frozen backdrop under waysip's overlay: waysip-core's `Image`, waysip-app's
  `BackgroundProvider` and `WaySip::with_background_provider`, and the backdrop argument
  of waysip-gui-ui's `Canvas::new` and `atoms::backdrop` (with `atoms::screenshot`).

- `waysip --freeze` and waysip's `freeze` feature, with its crates.io `libwayshot` 0.10 and
  `image` dependencies: freeze with `wayfreeze -- waysip` instead.

- waycapture-wayland's freeze: `screenshot_freeze`, `RegionCapturer::Freeze`,
  `FreezeCallback`, `Error::FreezeCallbackError` and its layer-shell, `wl_compositor` and
  viewporter bindings, with the `wayland-protocols-wlr` dependency. Freezing is
  `wayfreeze`'s (`wayfreeze-wayland` shows the captures).

- waysip-wayland: `OutputInfo::logical_name` and `logical_description`, xdg-output's copies
  of `screen.name` and `screen.description` (deprecated since xdg-output v3); output panels
  show `screen.name` and `screen.description`.
- waysip, libwaysip: the `frame-limit` feature, which did nothing (redraws follow the
  compositor's frame callbacks).
- waysip, libwaysip, waysip-core: the `benchmark` feature with `--bench`, `WaySip::with_bench`,
  `Selection::with_bench` / `frame_shown` and `AreaInfo::timestamps_total`; `app::run` no
  longer takes a diagnostics writer.
- wayshot: `--color` and the `color_picker` feature; colour picking leaves wayshot.
- wayshot: `--no-freeze` and `[base] freeze`; a config with `freeze` exits 2 naming it.
- wayshot: `-g`/`--geometry`, `--geometry-foreground-color`, `--geometry-background-color`,
  the `selector` feature and libwaysip, `[base] geometry_*_color` and `[geometry]` (a config
  with them exits 2 naming the key). Select a region with `wayshot -G "$(waysip)"`.
- wayshot: `--clipboard`, `[base] clipboard`, the `clipboard` feature and wl-clipboard-rs
  (a config with `clipboard` exits 2 naming it); use `wayshot - | wl-copy`. Notifications say
  "saved to" or "taken".

### Fixed

- CI failed in every build job since waycast's PipeWire stream (5858f14 and later): the
  images lacked `libpipewire` (`libpipewire-0.3.pc`) and `clang` (bindgen). Every workflow
  that builds installs both; `deploy_waycapture.yml` also `libjxl`, now the default.
- waycast's GPU read-back (`egl`, `vulkan`) opened the first GPU, not necessarily the
  compositor's: on a laptop with two, Vulkan took the AMD GPU while the compositor rendered
  on the NVIDIA one. It now opens the GPU the compositor names (the first one as before
  when that can't be matched). `VulkanBackend::render_node` names a backend's GPU.
- `wayshot --list-outputs` (and `-json`, `-info`) failed on a compositor without
  ext-image-copy-capture (GNOME, KDE without `kwin`); they now list the outputs there.
- waycapture-wayland's docs built without `capture` had a broken link (`cargo doc` with
  `-D warnings` failed).
- wayshot(1) named zwlr_screencopy_v1 ("such as sway and river"), which wayshot no longer
  uses, and listed no `kwin` feature.
- waycapture-kwin's test KWin forwards `LLVM_PROFILE_FILE`, so `scripts/coverage.sh` counts
  the programs run on it.
- On a compositor without ext-image-copy-capture (KDE, GNOME), every binary said "bind
  error: the requested global was not found in the registry": it now names the protocol
  (`Cannot find required wayland protocol: ext_image_copy_capture_manager_v1`).
- A region or point on no output was "no outputs supplied" (and wayshot logged an ERROR
  line first): waycapture-wayland's `Error::RegionOnNoOutput` names the region, waypicker
  says "no output has the point (X, Y)".
- waycapture-kwin's test KWin takes the slots sway's test harness takes, so the live tests
  never run twice as many compositors as there are slots.
- wayfreeze-wayland: `freeze_images` uploads as ARGB or XRGB8888 (`upload_format`), the
  formats every compositor has: KWin refused XBGR8888, its own screenshots' format.
- waysip: a surface configured to a new size while the compositor held its buffer kept
  the old buffer; the new one is made at once and the old destroyed when released.
- waycapture-wayland: dmabuf capture and screencasts always allocated a linear GBM buffer and
  failed with `EINVAL` on GPUs that offer no linear layout (NVIDIA). Buffers are now allocated
  with the modifiers the compositor advertises, linear only when it names none. Breaking:
  `DMAFrameFormat` has a `modifiers` field and is no longer `Copy`.
- waycapture-wayland: `refresh_toplevels` kept only the windows announced during that call,
  so after connecting (or any earlier refresh) it returned an empty list. Toplevels now come
  from smithay-client-toolkit's `ForeignToplevelList` on the registry queue: windows stay
  listed until closed, and windows closed since are dropped.
- waycapture-wayland: `create_screencast_with_shm` bound a new `wl_shm` global on every call
  and never released it; it uses the connection's.

## [1.9.0] - 2026-12-09

### Removed

- Dropped obsolete `zwlr-screencopy-v1` protocol support in `libwayshot`; `ext-image-copy-capture-v1` is now required.

### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Never run deploy workflows on `experimental/*` branches.

## [1.8.0] - 2026-12-08

### Added

- `wayshot-core` headless domain crate (BSD-2-Clause, `#![forbid(unsafe_code)]`) holding
  regions, transforms, SHM pixel conversion and stride row extraction, resize filter planning,
  slurp geometry parsing, and color formatting.
- `--no-config` CLI flag to ignore the default configuration file and use built-in defaults.
- `libwayshot` `testing` feature providing a private headless `sway` harness so live
  integration tests run in parallel without touching `WAYLAND_DISPLAY`.

### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Unified all workspace crates (`wayshot-core`, `libwayshot`, `wayshot`) under version `1.8.0`.
- Refactored `libwayshot` and `wayshot` into layered directory modules with workspace lints
  (`missing_docs`, `unsafe_code = "deny"`), port-based application orchestration, and
  structured `thiserror` error types (removing `eyre`).
- Default PNG compression level is `3` (matching the November audit speedup) and opaque RGBA
  captures drop the unused alpha channel before PNG encoding.
- Invalid CLI usage, invalid `--geometry-string`, invalid `--file-name-format`, and missing or
  invalid config files now exit with status `2` (runtime/Wayland errors exit `1`; `BrokenPipe`
  exits `0`).
- `config.toml` rejects unknown keys/tables and invalid option values (`#[serde(deny_unknown_fields)]`).
- Moved the example config to `examples/config.toml` and verified it matches built-in defaults.

### Fixed

- `wayshot-core::bounding_box` saturates extreme coordinate spans instead of truncating to
  `u32`, and `Transform::map_pixel` uses saturating subtraction to avoid underflow on
  degenerate sizes.
- `wayshot --color` now conflicts with `--toplevel` and `--choose-toplevel` (exit code 2),
  and `config.toml` rejects out-of-range or non-finite `[encoding.jxl]` `distance` (`0.0..=25.0`)
  and `effort` (`1..=10`) values at load time.
- `libwayshot` now destroys `wp_viewport` and `wl_surface` proxies created during
  `screenshot_freeze` (including on mid-setup errors), destroys `zwp_linux_buffer_params_v1` in
  `create_screencast_with_dmabuf`, destroys capture frames on unsupported-format / `set_len` /
  GBM errors, and reports `FramecopyFailed` when an `ext-image-copy-capture` session stops
  before advertising formats.
- `wayshot/build.rs` waits for `scdoc` child processes to finish before gzipping man pages and
  declares `cargo:rerun-if-changed` on `docs/*.scd`.

### Removed

- Removed the `waymirror-egl` demo crate and the `libwayshot` `waymirror` example (along
  with its `gl_loader` / `CECILL-2.1` dependency).
- Removed the in-repo Nix flake (`flake.nix`, `flake.lock`), `nix/` packaging/module files,
  and `.github/workflows/nix.yml`.

## [0.10.0-libwayshot] - 2026-11-07

### libwayshot 0.10.0

#### Added

- `SingleOutputInfo` for capturing a single `wl_output` with only the output handle and its transform by [@Decodetalkers](https://github.com/Decodetalkers) in [#448](https://github.com/waycrate/wayshot/pull/448)
- more unit tests, plus live capture, connection and screencast tests against a real (headless sway) compositor by [@Gigas002](https://github.com/Gigas002) in [#426](https://github.com/waycrate/wayshot/pull/426) and [#427](https://github.com/waycrate/wayshot/pull/427)
- Transform of the screencast is exported now, by [@Decodetalkers](https://github.com/Decodetalkers) in [#462](https://github.com/waycrate/wayshot/pull/462), which can be of help during screen capture

#### Fixed

- Instead of using put_pixel api of image, which will panic if the position out of bounds, we use get_pixel_mut_checked when generating the final image. This will return an Error instead of panicking the whole tas, by [@Decodetalkers](https://github.com/Decodetalkers) in [#459](https://github.com/waycrate/wayshot/pull/459)
- prefer the transform reported by ext-image-copy, and fall back to the `wl_output` transform only for wlr-screencopy by [@Decodetalkers](https://github.com/Decodetalkers) in [#425](https://github.com/waycrate/wayshot/pull/425)
- wrong size and overlay transform for rotated outputs on Hyprland by [@Gigas002](https://github.com/Gigas002) in [#457](https://github.com/waycrate/wayshot/pull/457)
- use packed stride for BGR888 capture by [@otakutyrant](https://github.com/otakutyrant) in [#446](https://github.com/waycrate/wayshot/pull/446)
- clippy warnings with Rust 1.98 by [@Gigas002](https://github.com/Gigas002) in [#438](https://github.com/waycrate/wayshot/pull/438)

[0.10.0-libwayshot]: https://github.com/waycrate/wayshot/compare/v1.6.0...v0.10.0-libwayshot

## [1.7.1-wayshot] - 2026-11-08
### wayshot 1.7.1

#### Added

- **`-G` / `--geometry-string`** to capture a fixed region from a geometry string (e.g. `wayshot -G "$(slurp)"`) by [@Gigas002](https://github.com/Gigas002) in [#460](https://github.com/waycrate/wayshot/pull/460)
- unit tests and CLI integration tests, run in CI against a real (headless sway) compositor by [@Gigas002](https://github.com/Gigas002) in [#426](https://github.com/waycrate/wayshot/pull/426) and [#427](https://github.com/waycrate/wayshot/pull/427)

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- use libc's `fork` instead of rustix for clipboard and notifications by [@Gigas002](https://github.com/Gigas002) in [#450](https://github.com/waycrate/wayshot/pull/450)
- Nix package: build man pages with `scdoc`, and only pull in `pango` when the selector or color picker is enabled by [@id3v1669](https://github.com/id3v1669) in [#430](https://github.com/waycrate/wayshot/pull/430)
- bump dependencies, including `libwaysip` 0.7, `dirs` 7, `clap`, `clap_complete`, `clap_complete_nushell`, `wl-clipboard-rs`, `notify-rust`, `toml`, `serde_json`, `thiserror`, `eyre`, `flate2`, `memmap2`, and `rust-lang/crates-io-auth-action` in CI

#### Fixed

- Use libwaysip 1.6.1 to fix [#337](https://github.com/waycrate/wayshot/issues/337)
- forked clipboard child no longer keeps the parent's stdio open, and exits once the clipboard copy is done by [@Gigas002](https://github.com/Gigas002) in [#427](https://github.com/waycrate/wayshot/pull/427)
- man pages were not installed by the Nix package by [@id3v1669](https://github.com/id3v1669) in [#430](https://github.com/waycrate/wayshot/pull/430)
- removed broken CLI integration tests by [@Gigas002](https://github.com/Gigas002) in [#455](https://github.com/waycrate/wayshot/pull/455)

#### Breaking Changes

- **`-g` / `--geometry`** no longer takes a value and only starts interactive region selection; geometry strings moved to **`-G` / `--geometry-string`** by [@Gigas002](https://github.com/Gigas002) in [#460](https://github.com/waycrate/wayshot/pull/460)
    - **Migration:** replace `wayshot -g "$(slurp)"` with `wayshot -G "$(slurp)"`.

### waymirror-egl

#### Added

- unit and CLI integration tests by [@Gigas002](https://github.com/Gigas002) in [#427](https://github.com/waycrate/wayshot/pull/427)

[1.7.0-wayshot]: https://github.com/waycrate/wayshot/compare/v1.6.0...v1.7.0-wayshot

## [1.6.0] - 2026-08-04

### libwayshot 0.9.0

#### Fixed

- screencast will continue allocate the memory, only when WayshotConnection is dead, the memory will be release in [@Decodetalkers](https://github.com/Decodetalkers) in [#390](https://github.com/waycrate/wayshot/pull/390)
- typo in toplevel list by [@Diax170](https://github.com/Diax170) in [#385](https://github.com/waycrate/wayshot/pull/385)
- guards & build with --no-default-features --all-targets flags by [@id3v1669](https://github.com/id3v1669) in [#396](https://github.com/waycrate/wayshot/pull/396)

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- Allow to use wl_output to invoke screenshot_single_output
- Allow to use ExtForeignToplevelHandle to invoke screenshot_toplevel
- Add new api try_clone
- better rotation logic by [@Decodetalkers](https://github.com/Decodetalkers) in [#411](https://github.com/waycrate/wayshot/pull/411)
- name style tidy up, remove wrong use of unwrap by [@Decodetalkers](https://github.com/Decodetalkers) in [#412](https://github.com/waycrate/wayshot/pull/412)

#### Breaking Changed

- separate dmabuf-related features by [@Gigas002](https://github.com/Gigas002)
- remove print_displays_info
- remove Toplevel from enum Region
- screencast now is another feature

### wayshot

#### Added

- list outputs and toplevels as json by [@Diax170](https://github.com/Diax170) in [#387](https://github.com/waycrate/wayshot/pull/387)
- Nix module and repackaged flake with feature flags by [@id3v1669](https://github.com/id3v1669) in [#392](https://github.com/waycrate/wayshot/pull/392)
- install manpages in Nix package by [@Diax170](https://github.com/Diax170) in [#393](https://github.com/waycrate/wayshot/pull/393)
- shell completions added to Nix flake by [@Diax170](https://github.com/Diax170) in [#386](https://github.com/waycrate/wayshot/pull/386)

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- remove invalid changelog from flake.nix by [@Diax170](https://github.com/Diax170) in [#388](https://github.com/waycrate/wayshot/pull/388)
- allow negative coordinates in geometry string by [@theripper-1920](https://github.com/theripper-1920) in [#418](https://github.com/waycrate/wayshot/pull/418)
- improve Nix flake and add flake.lock update action by [@Diax170](https://github.com/Diax170) in [#377](https://github.com/waycrate/wayshot/pull/377)

#### Breaking Changes

- use identifier to select toplevel by [@Decodetalkers](https://github.com/Decodetalkers) in [#381](https://github.com/waycrate/wayshot/pull/381)

## [1.5.0] - 2026-05-26

### libwayshot 0.8.0

#### Added

- optional **image** formats behind explicit Cargo features (JPEG, WebP, AVIF, …), with **PNG** still in defaults ([#324](https://github.com/waycrate/wayshot/pull/324), [@Gigas002](https://github.com/Gigas002)).
- optional **`egl`** feature and EGL path decoupled from a minimal default build ([#320](https://github.com/waycrate/wayshot/pull/320), [@Gigas002](https://github.com/Gigas002)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- initialize **DRM** only when the capture path needs it ([#326](https://github.com/waycrate/wayshot/pull/326), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Fixed

- wait for frame completion after **`FrameState::Finished`** to avoid corrupted frames ([#328](https://github.com/waycrate/wayshot/pull/328), [@HiFiveJazz](https://github.com/HiFiveJazz)).
- simpler resize / filter path for the region selector ([#329](https://github.com/waycrate/wayshot/pull/329), [@Gigas002](https://github.com/Gigas002)).
- incorrect color channel assignment in **ext-image-copy** format handling ([`bd0af7d`](https://github.com/waycrate/wayshot/commit/bd0af7d7c89cea083a051adcb1dbf1dacfe46e3c), [@Gigas002](https://github.com/Gigas002)).

#### Breaking Changes

- image encodings other than **PNG** require explicit Cargo features ([#324](https://github.com/waycrate/wayshot/pull/324), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** enable the codecs you need (`jpeg`, `webp`, `avif`, …) in `Cargo.toml` when building or depending on **libwayshot**.

### wayshot

#### Added

- Cargo **features** gating **clipboard**, **color picker**, **logger**, **notifications**, **selector**, **AVIF**, and **JPEG XL** ([#306](https://github.com/waycrate/wayshot/pull/306), [@Gigas002](https://github.com/Gigas002)).
- extended **`[notification]`** config: `icon`, `timeout_ms`, `urgency`, `app_name`, `success_summary`, `failure_summary`, `sound_name`, `transient`, `category` ([@Gigas002](https://github.com/Gigas002)).
- split CLI implementation into focused modules (`clipboard`, `color_picker`, `notification`, `logger`, `screenshot`, …) ([#306](https://github.com/waycrate/wayshot/pull/306), [@Gigas002](https://github.com/Gigas002)).
- **Freeze** before capture is **on by default**; set **`freeze`** in config, or pass **`--no-freeze`** on the CLI to disable (same idea as notifications) ([#309](https://github.com/waycrate/wayshot/pull/309), [@Gigas002](https://github.com/Gigas002)).
- **`--delay`** before taking the shot ([#318](https://github.com/waycrate/wayshot/pull/318), [@Gigas002](https://github.com/Gigas002)).
- **shell completions** generation ([#319](https://github.com/waycrate/wayshot/pull/319), [@Gigas002](https://github.com/Gigas002)).
- optional **geometry string** after **`-g`** (e.g. `wayshot out.png -g $"$(waysip -d)"`) ([#333](https://github.com/waycrate/wayshot/pull/333), [@Gigas002](https://github.com/Gigas002)).
- **`--geometry-foreground-color`** and **`--geometry-background-color`** for the region overlay ([#335](https://github.com/waycrate/wayshot/pull/335), [@saghen](https://github.com/saghen)).
- **`[geometry]`** config (**`foreground_color`**, **`background_color`**) for the region overlay ([`252c175`](https://github.com/waycrate/wayshot/commit/252c175f187b07b78c74f979ed2d06e42d8ca56b), [@saghen](https://github.com/saghen)).
- **`[notification]`** **`action`** config for a custom shell command when the notification is clicked ([`8039061`](https://github.com/waycrate/wayshot/commit/803906125b8c1a54c6c793d3e1dcd7beb684b62b), [@Suryansh-Dey](https://github.com/Suryansh-Dey)).
- **`--color`** optional output **format** (`plain`, `hex`, `hex-alpha`, `rgb`, `rgba`, `hsl`) ([`d32e90c`](https://github.com/waycrate/wayshot/commit/d32e90c639def18ed22e4b7ddce029e9faf4e632), [@Gigas002](https://github.com/Gigas002) and [@0xsamalt](https://github.com/0xsamalt)).
- **`--open-location`** to open the saved image path ([#283](https://github.com/waycrate/wayshot/pull/283), [@Suryansh-Dey](https://github.com/Suryansh-Dey)).
- **`--silent`** alias **`--no-notifications`** ([`19a605b`](https://github.com/waycrate/wayshot/commit/19a605b4fb0d5f6fc8b14401ff1a2522403cb50e), [@Gigas002](https://github.com/Gigas002)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- **Nix** flake dev shell and package ([#336](https://github.com/waycrate/wayshot/pull/336), [@saghen](https://github.com/saghen)).
- CI split into workflow files, plus **`cargo deny`** and related checks ([#315](https://github.com/waycrate/wayshot/pull/315), [@Gigas002](https://github.com/Gigas002)).
- JPEG XL (**`jxl`** feature): **[jxl-encoder](https://github.com/imazen/jxl-encoder)** (pure Rust, **AGPL-3.0-or-later**) replaces **jpegxl-rs** and system **libjxl**. **`[encoding.jxl]`** keys (`lossless`, `distance`, `effort`) are unchanged; encoded files may differ slightly from libjxl at the same settings. CI and the Nix flake no longer install **libjxl**.

#### Fixed

- **`color_picker`** / **`selector`** feature wiring and docs ([#339](https://github.com/waycrate/wayshot/pull/339), [@saghen](https://github.com/saghen)).
- **Dependabot** GitHub Actions config regression ([#345](https://github.com/waycrate/wayshot/pull/345), [@Gigas002](https://github.com/Gigas002)).
- clipboard uses explicit **MIME** types per encoding instead of autodetect ([`be5683b`](https://github.com/waycrate/wayshot/commit/be5683b116be0ad8e9a7ecbc0ade34d611df6685), [@RustyCoderX](https://github.com/RustyCoderX)).
- empty **`-g`** geometry string no longer falls through to interactive region selection ([`99ba370`](https://github.com/waycrate/wayshot/commit/99ba370aeede6c23f75a723261e01c763067ff4d), [@Gigas002](https://github.com/Gigas002)).

#### Breaking Changes

- **wayshot** and **waymirror-egl** are **GPL-3.0**; **libwayshot** stays **BSD-2-Clause** ([#311](https://github.com/waycrate/wayshot/pull/311), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** confirm licensing and redistribution obligations for anything you ship or vendor; see `LICENSE-GPL` and `LICENSE-BSD`.
- **`-g` / `--geometry`** accepts an optional **geometry string** (e.g. from slurp / `waysip -d`); a token immediately after **`-g`** is now treated as that string, not the output file ([#333](https://github.com/waycrate/wayshot/pull/333), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** if you relied on **`wayshot -g FILE`** (output path right after **`-g`**), use **`wayshot FILE -g`** instead. Invocations like **`wayshot -g --clipboard`** are unchanged.

## [1.4.6] - 2026-03-09

### libwayshot 0.7.3

#### Added

- **`size`** and **`position`** fields on **`OutputInfo`** ([`b5c5896`](https://github.com/waycrate/wayshot/commit/b5c58965a42ba3ac2ac918874b079d27553f248b), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- screencast / capture API cleanup ([`9722235`](https://github.com/waycrate/wayshot/commit/972223507577ef7f40d49bf035e9238f5eca7cd4), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Fixed

- **ext-image-copy** frame state can advertise **multiple** SHM formats; handle the full set instead of assuming one ([#307](https://github.com/waycrate/wayshot/pull/307), [@Decodetalkers](https://github.com/Decodetalkers)).
- replace `unwrap()` calls with proper **`Result`** handling ([#294](https://github.com/waycrate/wayshot/pull/294), [@0xsamalt](https://github.com/0xsamalt)).
- avoid cloning the image buffer where a shared view is enough ([#290](https://github.com/waycrate/wayshot/pull/290), [@Nuhiat-Arefin](https://github.com/Nuhiat-Arefin)).

### wayshot

#### Added

- **`--silent`** (quiet non-error output) ([#280](https://github.com/waycrate/wayshot/pull/280), [@Suryansh-Dey](https://github.com/Suryansh-Dey)).

[1.4.6]: https://github.com/waycrate/wayshot/compare/1.4.5...v1.4.6

## [1.4.5] - 2026-01-20

### libwayshot 0.7.2

#### Fixed

- `reexport` now exposes **`ExtForeignToplevelHandleV1`** (the handle type), not **`ExtForeignToplevelListV1`** ([`2259223`](https://github.com/waycrate/wayshot/commit/2259223eb224bf6c98f04e05e10b53e4d5cd2f2f), [@Decodetalkers](https://github.com/Decodetalkers)).

[1.4.5]: https://github.com/waycrate/wayshot/compare/1.4.4...v1.4.5

## [1.4.4] - 2026-01-20

### libwayshot 0.7.1

#### Fixed

- correct **re-export** of `ExtForeignToplevelHandle` at the crate root ([`2709211`](https://github.com/waycrate/wayshot/commit/27092119725aea89c9124f79211dc39cefad49cb), [@Decodetalkers](https://github.com/Decodetalkers)).

[1.4.4]: https://github.com/waycrate/wayshot/compare/1.4.3...v1.4.4

## [1.4.3] - 2026-01-20

### libwayshot 0.7.0

#### Added

- **Color capture** (sampling) API ([#258](https://github.com/waycrate/wayshot/pull/258), [@Decodetalkers](https://github.com/Decodetalkers)).
- **Screencast EGL** path, **r-egl-wayland** integration, static EGL (no `egl::Instance`), DMabuf `AsRef` usage, and **waymirror-egl** rework ([#270](https://github.com/waycrate/wayshot/pull/270), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- **Error** types and handling ([#252](https://github.com/waycrate/wayshot/pull/252), [@dhruvDev23](https://github.com/dhruvDev23)).
- **libdrm**-oriented buffer logic where applicable ([#270](https://github.com/waycrate/wayshot/pull/270), [@Decodetalkers](https://github.com/Decodetalkers)).
- Rotation: do not swap width/height when the image buffer is already correctly oriented ([#256](https://github.com/waycrate/wayshot/pull/256), [@AndreasBackx](https://github.com/AndreasBackx)).

#### Fixed

- Avoid panic when **ext-foreign-toplevel-list** is unavailable; degrade gracefully ([#266](https://github.com/waycrate/wayshot/pull/266), [@Decodetalkers](https://github.com/Decodetalkers)).
- EGL capture: roundtrip errors, **FD leaks**, and incorrect color in some paths ([#270](https://github.com/waycrate/wayshot/pull/270), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Breaking Changes

- Many capture / screenshot entry points now take arguments in a fixed order: **target → options → cursor → optional region** ([#270](https://github.com/waycrate/wayshot/pull/270), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** update call sites to the new parameter order; consult current `libwayshot` method signatures.
- **`WayshotTarget`** / foreign toplevel handles must be chosen from targets libwayshot already knows about (not an arbitrary foreign id alone) ([#270](https://github.com/waycrate/wayshot/pull/270), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** enumerate toplevels via libwayshot, then select the matching target.
- **`try_init_buf`** no longer returns the initialized buffer from the same return channel; use `()` / `Error` only ([#270](https://github.com/waycrate/wayshot/pull/270), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** follow the updated init + capture flow in the docs / examples.

### wayshot

#### Added

- **JPEG XL**-specific options in the config file ([#255](https://github.com/waycrate/wayshot/pull/255), [@Gigas002](https://github.com/Gigas002)).
- **PNG**-specific encoder options in the config file ([#268](https://github.com/waycrate/wayshot/pull/268), [@Gigas002](https://github.com/Gigas002)).

[1.4.3]: https://github.com/waycrate/wayshot/compare/1.4.2...v1.4.3

## [1.4.2] - 2025-12-18

### libwayshot 0.6.0

#### Added

- **ext-image-copy** path enabled for capture ([#245](https://github.com/waycrate/wayshot/pull/245), [@xonx4l](https://github.com/xonx4l)).
- DMabuf screen logic for the screencast path (refresh / GBM discovery, libwaysip bump, docs) ([#248](https://github.com/waycrate/wayshot/pull/248), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- return **GBM** errors instead of panicking ([#247](https://github.com/waycrate/wayshot/pull/247), [@dhruvDev23](https://github.com/dhruvDev23); first contribution).

#### Fixed

- region and screenshot capture had **incorrect dimensions** under **ext-image-copy** (also fixes cross-output area selection in the CLI) ([`e9ba46b`](https://github.com/waycrate/wayshot/commit/e9ba46be0fca25bf784e34bb9c2321b75ae6b55d), [@Decodetalkers](https://github.com/Decodetalkers)).

[1.4.2]: https://github.com/waycrate/wayshot/compare/1.4.1...v1.4.2

## [1.4.1] - 2025-12-15

### libwayshot 0.5.0

#### Added

- public `screencast` module and helpers, split from the screenshot-oriented surface ([`279896a`](https://github.com/waycrate/wayshot/commit/279896a060adaa385a8c6b59a38864468c2a18d8), [@Decodetalkers](https://github.com/Decodetalkers)).
- size API on output / screencast capture ([`c4dc48e`](https://github.com/waycrate/wayshot/commit/c4dc48e2de9592de1dee3fe8f7eee36673dd73c7), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- screencast capture path refined for OBS-style integration ([`d481448`](https://github.com/waycrate/wayshot/commit/d481448cece7f4ebffb1858a52d8d901bd69cf69), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Fixed

- output capture sometimes missed the negotiated frame format ([`c4dc48e`](https://github.com/waycrate/wayshot/commit/c4dc48e2de9592de1dee3fe8f7eee36673dd73c7), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Breaking Changes

- `Size` is now generic (`Size<T = u32>`) ([`279896a`](https://github.com/waycrate/wayshot/commit/279896a060adaa385a8c6b59a38864468c2a18d8), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** specify `Size<u32>` (or another `T`) where type inference no longer resolves, and update patterns that assumed a non-generic `Size`.

[1.4.1]: https://github.com/waycrate/wayshot/compare/1.4.0...v1.4.1

## [1.4.0] - 2025-12-13

### libwayshot 0.4.0

#### Added

- BGR888 buffer format support ([#82](https://github.com/waycrate/wayshot/pull/82), [@vivienm](https://github.com/vivienm)).
- `FrameGuard`, `ScreenCapturer`, and `LogicalRegion` / `EmbeddedRegion` ([#90](https://github.com/waycrate/wayshot/pull/90), [@Shinyzenith](https://github.com/Shinyzenith), [@AndreasBackx](https://github.com/AndreasBackx)).
- Freeze capture pipeline ([#90](https://github.com/waycrate/wayshot/pull/90), [@Shinyzenith](https://github.com/Shinyzenith)).
- Scaling / HiDPI handling in the capture path ([#90](https://github.com/waycrate/wayshot/pull/90), [@Shinyzenith](https://github.com/Shinyzenith), [@AndreasBackx](https://github.com/AndreasBackx)).
- zwlr-screencopy DMabuf capture and EGL helpers (`waymirror-egl` demo) ([#122](https://github.com/waycrate/wayshot/pull/122), [#90](https://github.com/waycrate/wayshot/pull/90), [@CheerfulPianissimo](https://github.com/CheerfulPianissimo)).
- public `capture_output_frame_get_state_shm` for negotiated SHM format ([#151](https://github.com/waycrate/wayshot/pull/151), [@Decodetalkers](https://github.com/Decodetalkers)).
- `capture_output_frame_shm_fd_with_format` and `get_available_frame_formats` for portal-style integration ([#207](https://github.com/waycrate/wayshot/pull/207), [@nicolo-mn](https://github.com/nicolo-mn)).
- ext-foreign-toplevel and related protocols; richer `OutputInfo` (scale, xdg output metadata) ([#206](https://github.com/waycrate/wayshot/pull/206), [@Rishik-Y](https://github.com/Rishik-Y)).
- JPEG-XL via `jpegxl-rs` ([#193](https://github.com/waycrate/wayshot/pull/193), [@Gigas002](https://github.com/Gigas002)).
- unit tests for `error`, `output`, `region` ([#228](https://github.com/waycrate/wayshot/pull/228), [@xonx4l](https://github.com/xonx4l)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- fewer allocations, slice-based APIs ([#99](https://github.com/waycrate/wayshot/pull/99), [@murlakatamenka](https://github.com/murlakatamenka)).
- clipboard / process helpers use `rustix` instead of `nix` ([#120](https://github.com/waycrate/wayshot/pull/120), [#90](https://github.com/waycrate/wayshot/pull/90), [@Shinyzenith](https://github.com/Shinyzenith), [@AndreasBackx](https://github.com/AndreasBackx)).
- callback APIs use generics instead of caller-supplied `Box` ([#150](https://github.com/waycrate/wayshot/pull/150), [@Decodetalkers](https://github.com/Decodetalkers)).
- optional `image` codec features line up with crate feature flags ([#179](https://github.com/waycrate/wayshot/pull/179), [@Decodetalkers](https://github.com/Decodetalkers)).
- DMabuf is only wired for zwlr-screencopy; ext-image-copy does not use DMabuf in this release ([`cd1da42`](https://github.com/waycrate/wayshot/commit/cd1da425aa9ce8861a0edf3f1727719f998e386a), [`630e8bad`](https://github.com/waycrate/wayshot/commit/630e8bad47d10d97154737da91c3d102fa9148cc), [@Decodetalkers](https://github.com/Decodetalkers)).

#### Fixed

- ext-image-copy buffer placement with screencopy ([`c48fac4`](https://github.com/waycrate/wayshot/commit/c48fac4572d60bd8665c84babd6fcf7f5443306b), [@Decodetalkers](https://github.com/Decodetalkers)).
- layer-shell overlay on **niri** (roundtrip / anchor) ([`28331dcc`](https://github.com/waycrate/wayshot/commit/28331dcc3886f8b9e6bc09f9951fe59744c16acf), [@uncomfyhalomacro](https://github.com/uncomfyhalomacro)).

#### Breaking Changes

- legacy `screenshot` APIs deprecated or restricted where **ext-image-copy** differs from **zwlr-screencopy**; use **`screenshot_freeze`** instead ([`c0065d3`](https://github.com/waycrate/wayshot/commit/c0065d37547bc18729d052a6e89628c34c3d3097), [`21cfa0f`](https://github.com/waycrate/wayshot/commit/21cfa0f36c7c3b7ce6ba4998f0e9ae6808d93ec0), [@Decodetalkers](https://github.com/Decodetalkers)). Some paths (e.g. color picker) keep the old API on purpose ([`73df58e`](https://github.com/waycrate/wayshot/commit/73df58ef030c97e89d2b77f0a3788ef26ef00b83)).
    - **Migration:** move affected call sites to **`screenshot_freeze`**; re-read deprecation on the symbols you use.
- `FrameGuard` carries side / transform metadata ([`1af8f788`](https://github.com/waycrate/wayshot/commit/1af8f78840c3f20b74e0225a747505f8a4eaf73f), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** update construction and pattern matches to include the new fields.

### wayshot

#### Added

- `clap` derive CLI: optional `[OUTPUT]`, `--log-level`, `--encoding` and kebab-case options with aliases ([#90](https://github.com/waycrate/wayshot/pull/90), [@AndreasBackx](https://github.com/AndreasBackx)).
- freeze mode before region / output selection ([#90](https://github.com/waycrate/wayshot/pull/90), [@Shinyzenith](https://github.com/Shinyzenith)).
- `--clipboard` with optional background daemon ([#91](https://github.com/waycrate/wayshot/pull/91), [@Shinyzenith](https://github.com/Shinyzenith); also [#90](https://github.com/waycrate/wayshot/pull/90)).
- WebP, AVIF, JPEG-XL ([#98](https://github.com/waycrate/wayshot/pull/98), [#141](https://github.com/waycrate/wayshot/pull/141), [#193](https://github.com/waycrate/wayshot/pull/193); [@Gigas002](https://github.com/Gigas002) in [#141](https://github.com/waycrate/wayshot/pull/141) and [#193](https://github.com/waycrate/wayshot/pull/193)).
- default filename patterns and `--timestamp` ([#93](https://github.com/waycrate/wayshot/pull/93), [@Shinyzenith](https://github.com/Shinyzenith)).
- directory as output path resolves filename inside it ([#96](https://github.com/waycrate/wayshot/pull/96), [@Shinyzenith](https://github.com/Shinyzenith)).
- TOML config and `--config` ([#154](https://github.com/waycrate/wayshot/pull/154), [@Gigas002](https://github.com/Gigas002)).
- `--file-name-format` with `~` and env expansion ([#145](https://github.com/waycrate/wayshot/pull/145), [@Gigas002](https://github.com/Gigas002)).

#### Changed

- wayshot: stdout has its own flag, `--stdout`; FILE is a path only, and `-` exits 2 naming
  `--stdout`. Outputs named on the command line replace the config's `[base] file` /
  `[base] stdout`: `wayshot --stdout` saves no file, `wayshot out.png --stdout` writes both.
- libwaysip 0.4 and API follow-ups ([#152](https://github.com/waycrate/wayshot/pull/152), [`7d32d38`](https://github.com/waycrate/wayshot/commit/7d32d389833f2ab6d4fe91bdaa6ad4dca9ee90d5), [`8f97ffe`](https://github.com/waycrate/wayshot/commit/8f97ffe00f1520f14b681852171412f7c7f4481f), [@uncomfyhalomacro](https://github.com/uncomfyhalomacro)).

#### Breaking Changes

- colored output, help text, and option renames (“friendly CLI”) ([#134](https://github.com/waycrate/wayshot/pull/134), [@Gigas002](https://github.com/Gigas002)).
    - **Migration:** update scripts and wrappers that parse `--help`, grep for old long option names, or assume plain stderr; use the current kebab-case flags and check `wayshot --help` for aliases where the old spellings still work.
- region selection uses **libwaysip** in-process instead of spawning **slurp** ([#152](https://github.com/waycrate/wayshot/pull/152), [`586ee25`](https://github.com/waycrate/wayshot/commit/586ee258f824a6fc71d796272ffa9635236cc226), [@Decodetalkers](https://github.com/Decodetalkers)).
    - **Migration:** drop expectations that `slurp` is run externally or that `-s` forwards arguments to slurp; adjust automation that wrapped or mocked slurp; rely on wayshot’s built-in selector (and libwaysip behavior) only.

#### Fixed

- `-` / stdout no longer creates an empty file in cwd ([`a5575b6`](https://github.com/waycrate/wayshot/commit/a5575b6c9c3f12426309ac0309ce6f012cf4d729), [@uncomfyhalomacro](https://github.com/uncomfyhalomacro)).
- embedded region selection on adjacent outputs ([#199](https://github.com/waycrate/wayshot/pull/199), [@Pestdoktor](https://github.com/Pestdoktor)).

[1.4.0]: https://github.com/waycrate/wayshot/compare/1.3.1...v1.4.0
[1.5.0]: https://github.com/waycrate/wayshot/compare/v1.4.6...v1.5.0
[1.6.0]: https://github.com/waycrate/wayshot/compare/v1.5.0...v1.6.0
[Unreleased]: https://github.com/waycrate/wayshot/compare/v1.7.0...HEAD
