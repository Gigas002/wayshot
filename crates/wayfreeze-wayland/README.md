# wayfreeze-wayland

Freezes the screen: one `wlr-layer-shell` overlay surface per output that attaches the
captured `wl_buffer` it is given (`waycapture_wayland::CapturedBuffer`, dmabuf or shm) as it
is, never reading or converting it. `wp_viewporter` sizes each to its output's logical size
when the compositor has it. `freeze_images` shows images the CPU has instead
(`waycapture_wayland::shm::Image`, as KWin's ScreenShot2 sends them): each is copied into
a shared-memory buffer, shown upright, and freed with the overlays. Dropping the `Freeze`
(or `unfreeze`) removes the surfaces.

It captures nothing itself: `wayfreeze-app` captures and hands the buffers over.

License: BSD-2-Clause AND MIT ([LICENSE](LICENSE)): libwayshot's and waysip's freeze.
