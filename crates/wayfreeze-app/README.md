# wayfreeze-app

wayfreeze's use case: capture every output into a `wl_buffer` (a dmabuf on the GPU the
compositor names, else shm), hand the buffers to `wayfreeze-wayland` unconverted, run a
command, and unfreeze when it exits. `Frozen` is the frozen screen; `run_frozen` the whole
flow.

| Feature  | Default | What it enables |
|----------|---------|-----------------|
| `dmabuf` | yes     | Captures into GPU buffers when the compositor names its device; without it, always shm |
| `kwin`   | no      | When the compositor lacks ext-image-copy-capture (KDE), freezes on KWin's ScreenShot2 images, uploaded into shm (`Frozen::freeze_kwin`) |

License: BSD-2-Clause AND MIT ([LICENSE](LICENSE)): libwayshot's and waysip's freeze.
