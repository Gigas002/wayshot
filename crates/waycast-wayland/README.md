# waycast-wayland

waycast's platform layer on Wayland: a continuous `ext-image-copy-capture-v1` session on an
output (`Session`). It reads the compositor's buffer constraints (size, shm formats, dmabuf
formats) and captures frame after frame, reporting each frame's damage.

License: BSD-2-Clause ([LICENSE](LICENSE)), libwayshot's screencast.
