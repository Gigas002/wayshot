<p align=center>
  <img src="https://git.sr.ht/~shinyzenith/wayshot/blob/main/docs/assets/wayshot.png" alt=wayshot width=60%>
  <p align=center>A native, blazing-fast 🚀🚀🚀 screenshot tool for wlroots based compositors such as sway and river written in Rust.</p>

  <p align="center">
  <a href="./LICENSE-GPL"><img src="https://img.shields.io/github/license/waycrate/wayshot?style=flat-square&logo=appveyor"></a>
  <img src="https://img.shields.io/badge/cargo-v1.8.0-green?style=flat-square&logo=appveyor">
  <img src="https://img.shields.io/github/issues/waycrate/wayshot?style=flat-square&logo=appveyor">
  <img src="https://img.shields.io/github/forks/waycrate/wayshot?style=flat-square&logo=appveyor">
  <img src="https://img.shields.io/github/stars/waycrate/wayshot?style=flat-square&logo=appveyor">
  <br>
  <img src="https://repology.org/badge/vertical-allrepos/wayshot.svg">
  </p>
</p>

# Repository

This workspace also holds [waysip](./crates/waysip), the area selector (imported from
[waysip](https://github.com/waycrate/waysip) with its history), [waypicker](./crates/waypicker),
the color picker, [wayfreeze](./crates/wayfreeze), which freezes the screen while a command
runs (`wayfreeze -- sh -c 'wayshot -G "$(waysip)"'`), [waycast](./crates/waycast), which
streams an output as raw frames or a PipeWire stream, and their library crates
([crates/README.md](./crates/README.md)).

# Portal integration

[xdg-desktop-portal-luminous](https://github.com/waycrate/xdg-desktop-portal-luminous) is a xdg-desktop-portal backend for wlroots based compositors, providing screenshot and screencast capabilities.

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

Shell completions:

```bash
wayshot --completions fish | source
wayshot --completions zsh > ~/.zfunc/_wayshot
wayshot --completions bash > /etc/bash_completion.d/wayshot
wayshot --completions elvish >> ~/.config/elvish/rc.elv
wayshot --completions pwsh >> $PROFILE
wayshot --completions nushell | save -f ~/.config/nushell/completions/wayshot.nu
```

# Optional features

The default build has `jpeg`, `webp`, `jxl-libjxl` and `logger`. Add others, or build a smaller set:

```bash
cargo build --features avif,notifications,completions
cargo build --no-default-features --features logger
```

| Feature         | What it adds                                                        | Extra dependency          |
| --------------- | ------------------------------------------------------------------- | ------------------------- |
| `jpeg`          | JPEG encoding (`--encoding` / `.jpg`)                               | via `image`               |
| `pnm`           | PNM/PPM encoding (`--encoding` / `.ppm`)                            | via `image`               |
| `qoi`           | QOI encoding (`--encoding` / `.qoi`)                                | via `image`               |
| `webp`          | WebP encoding (`--encoding` / `.webp`)                              | via `image`               |
| `avif`          | AVIF encoding (`--encoding` / `.avif`)                              | rav1e (via `image`)       |
| `jxl-libjxl`    | JPEG-XL encoding (`--encoding` / `.jxl`) through the system libjxl  | jpegxl-rs, libjxl         |
| `jxl`           | JPEG-XL encoding through jxl-encoder (`jxl-libjxl` wins if both on) | `jxl-encoder`             |
| `logger`        | `--log-level` flag, tracing output to stderr                        | tracing-subscriber        |
| `notifications` | Desktop notifications after each capture; configurable click action | notify-rust, libc         |
| `completions`   | `--completions <SHELL>` flag, generate shell completion scripts     | clap_complete (+ nushell) |
| `kwin`          | Capture on KDE through KWin's ScreenShot2 (no window list there)     | zbus                      |

KWin may answer ScreenShot2 (and waycast's screencast) only to programs whose `.desktop`
file grants it. With a `kwin` build, install each tool's file:

```bash
install -Dm644 crates/wayshot/data/wayshot.desktop /usr/share/applications/wayshot.desktop
# likewise crates/waypicker/data/waypicker.desktop, crates/wayfreeze/data/wayfreeze.desktop
# and crates/waycast/data/waycast.desktop for those tools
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

# Installation

## AUR:

`wayshot-git` & `wayshot-bin` have been packaged.

## Compile time dependencies:

- rustup
- make
- pkg-config

## Compiling:

- `git clone https://github.com/waycrate/wayshot && cd wayshot`
- `make setup`
- `make`
- `sudo make install`

# Support:

1. https://matrix.to/#/#waycrate-tools:matrix.org
2. https://discord.gg/KKZRDYrRYW

# Smithay Developers:

Massive thanks to smithay developer <a href="https://github.com/cmeissl">Cmeissl</a> and <a href="https://github.com/vberger">Victor Berger</a>. Without them this project won't be possible as my wayland knowledge is limited.
