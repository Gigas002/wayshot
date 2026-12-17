# wayshot

The binary: screenshots for Wayland compositors implementing ext-image-copy-capture-v1
(and KDE through KWin with `kwin`). It parses the command line and
`~/.config/wayshot/config.toml` into a `wayshot-app` request, lists outputs and windows,
writes the image to a file and/or stdout (`--stdout`) and sends a notification
(`notifications`). It selects nothing itself: a region comes from `-G`.

```bash
wayshot                          # every output, to a timestamped file
wayshot shot.png -G "$(waysip)"  # a region
wayshot --stdout | wl-copy       # to the clipboard
```

`wayshot --help` lists the flags; [examples/config.toml](../../examples/config.toml) the
config's settings; the [README](../../README.md#optional-features) the features
(`png`, `jxl-libjxl` and `logger` by default). With `kwin`, KWin may answer only programs
whose `.desktop` file grants it: [data/wayshot.desktop](data/wayshot.desktop).

Exit codes: `0` on success, `1` on runtime, Wayland or I/O errors, `2` on invalid usage or
configuration.

What it may depend on: [crates/README.md](../README.md).

License: GPL-3.0-or-later ([LICENSE](LICENSE)).
