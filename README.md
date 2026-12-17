<p align=center>
  <img src="https://git.sr.ht/~shinyzenith/wayshot/blob/main/docs/assets/wayshot.png" alt=wayshot width=60%>
  <p align=center>A native, blazing-fast 🚀🚀🚀 screenshot tool for wlroots based compositors such as sway and river written in Rust.</p>

</p>

# Repository

wayshot takes screenshots. Its sibling tools each live in their own repository
(below); the shell combines them: `wayshot -G "$(waysip)"`.

# Some usage examples:

NOTE: `wayshot --help` lists the flags; [examples/config.toml](./examples/config.toml) the
config file's settings.

wayshot selects nothing itself. Capture a region selected with `waysip` (or `slurp`):

```bash
wayshot FILE -G "$(waysip)"
# or with a literal geometry string:
wayshot -G "783,746 177x251"
```

Fullscreen:

```bash
wayshot
```

Screenshot and copy to clipboard (with `wl-copy` from wl-clipboard):

```bash
wayshot --stdout | wl-copy
```

Capture a specific output:

```bash
wayshot --list-outputs   # see available output names
wayshot -o eDP-1
```

Interactively choose a window to capture:

```bash
wayshot --choose-toplevel
```

Pick a hex color code, with [waypicker](./crates/waypicker):

```bash
waysip -p | waypicker -f hex
```

# Optional features

The default build has `png`, `jxl-libjxl` and `logger`. Add others, or build a smaller set:

```bash
cargo build --features avif,notifications
cargo build --no-default-features --features logger
```

| Feature         | What it adds                                                        | Extra dependency          |
| --------------- | ------------------------------------------------------------------- | ------------------------- |
| `png`           | PNG encoding (`--encoding` / `.png`); always built in, only a name  | via `image`               |
| `jpeg`          | JPEG encoding (`--encoding` / `.jpg`)                               | via `image`               |
| `pnm`           | PNM/PPM encoding (`--encoding` / `.ppm`)                            | via `image`               |
| `qoi`           | QOI encoding (`--encoding` / `.qoi`)                                | via `image`               |
| `webp`          | WebP encoding (`--encoding` / `.webp`)                              | via `image`               |
| `avif`          | AVIF encoding (`--encoding` / `.avif`)                              | rav1e (via `image`)       |
| `jxl-libjxl`    | JPEG-XL encoding (`--encoding` / `.jxl`) through the system libjxl  | jpegxl-rs, libjxl         |
| `jxl`           | JPEG-XL encoding through jxl-encoder (`jxl-libjxl` wins if both on) | `jxl-encoder`             |
| `logger`        | `--log-level` flag, tracing output to stderr                        | tracing-subscriber        |
| `notifications` | Desktop notifications after each capture                            | notify-rust               |
| `kwin`          | Capture on KDE through KWin's ScreenShot2 (no window list there)     | zbus                      |

KWin may answer ScreenShot2 only to programs whose `.desktop` file grants it. With a
`kwin` build, install wayshot's:

```bash
install -Dm644 crates/wayshot/data/wayshot.desktop /usr/share/applications/wayshot.desktop
```

The JPEG XL encoders' speed and file sizes: [docs/AUDIT.md](docs/AUDIT.md) §3.

## Clipboard

wayshot doesn't touch the clipboard; pipe stdout to `wl-copy`:

```bash
wayshot --stdout | wl-copy
```

Alternatively, set `stdout = true` in your config file to always write to stdout, then pipe as usual.

## Configuration and exit codes

Wayshot reads `$XDG_CONFIG_HOME/wayshot/config.toml` (falling back to `~/.config/wayshot/config.toml`), or the file given with `--config <PATH>`. Pass `--no-config` to ignore the default config file and use built-in defaults. See [`examples/config.toml`](./examples/config.toml).

Exit codes: `0` on success (or `BrokenPipe` on stdout), `1` on runtime/Wayland/I/O errors, `2` on invalid CLI usage or invalid/missing configuration files.

## Crates

- [`wayshot-core`](crates/wayshot-core/README.md)
- [`wayshot-app`](crates/wayshot-app/README.md)
- [`wayshot`](crates/wayshot/README.md)

What each owns and may depend on: [crates/README.md](crates/README.md).

## Related repositories

- [waycapture](https://github.com/gigas002/waycapture): Screen capture for Wayland compositors: geometry, ext-image-copy-capture, KWin.
- [waypicker](https://github.com/gigas002/waypicker): Color picker for Wayland compositors implementing ext-image-copy-capture-v1.
- [waycast](https://github.com/gigas002/waycast): Screencast for Wayland compositors: raw frames or a PipeWire stream.
- [wayfreeze](https://github.com/gigas002/wayfreeze): Freezes the screen of a Wayland compositor while a command runs.
- [waysip](https://github.com/gigas002/waysip/tree/experimental/ng): Area selector for Wayland compositors, like slurp.
