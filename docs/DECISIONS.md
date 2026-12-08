# Decisions

Why waysip is the way it is. One entry per decision: dependencies above all
(ARCHITECTURE.md §10.2), but also layouts, formats and trade-offs a newcomer would
question. Newest last. When a decision is reversed, add a new entry and point the old one
to it; don't delete history.

Format:

```markdown
## <YYYY-MM-DD> <short title>

**Decision**: <what>. **Why**: <the reason, the constraint>. **Alternatives**: <what else
was considered, and why not>. **Cost**: <weight, binary size, lock-in>, if any.
```

---

## 2026-12-07 The rust template's rules, docs and gates

**Decision** (the user, through the QA selector): waysip takes the rust template's
architecture (ARCHITECTURE.md), crate rules (CRATES.md, checked by
`scripts/check_crates.py`), scripts and quality gates, and its agent docs. The crates stay
at the repository root. **Why**: the same rules and checks as the owner's other Rust
projects, and a structure where the overlay's logic is tested without a compositor.
**Alternatives**: keeping waysip's own layout (no layer rules, no crate gate). **Cost**: a
refactor (ARCHITECTURE.md §0, docs/PLAN.md).

## 2026-12-07 The target crates

**Decision** (the user): the domain (geometry, the selection, box parsing) moves into a new
headless `waysip-core`; the Wayland connection into a platform crate, `waysip-wayland`; the
drawing into a design system, `waysip-gui-ui`. `libwaysip` keeps its name and `WaySip` and
becomes the overlay as a library: the loop over the platform's ports and the selector
screen. Its public API may change; the version says so. **Why**: wayshot's `selector`
feature runs a selection through `libwaysip::WaySip`, so the overlay has to stay a library;
keeping the name keeps wayshot's dependency. **Alternatives**: a headless `libwaysip` and a
new overlay crate (wayshot and every other user would change crates); the template's
layers inside the existing two crates (no compiler-checked boundaries); keeping the API
with a facade (code kept only for compatibility).

## 2026-12-07 CI: the template's workflows in an Arch container

**Decision** (the user): the template's build, lint (fmt, crates, clippy), test (three
levels, then coverage), doc, typos and deny workflows replace waysip's check workflows;
`deploy_libwaysip.yml`, `deploy_waysip.yml` and the Nix flake stay (the Nix flake was
dropped on 2026-12-08; see below). Jobs that compile run in
`archlinux:latest`, as before, for cairo, pango and wayland (replaced by `fontconfig` in
the 2026-12-08 `vello_cpu`/`parley` switch below). **Why**: CI runs the same
commands as `scripts/gates.sh`, so a green gate locally means a green CI. **Alternatives**:
keeping the old workflows and adding the crates gate (CI and the gates would drift).

## 2026-12-07 `unsafe` denied, not forbidden

**Decision**: the workspace denies `unsafe_code` instead of forbidding it, and the one
`unsafe` block, mapping the overlay's shared-memory file, allows it in place with its
safety reason. **Why**: the compositor reads the overlay from that memory, and mapping a
file is `unsafe` in Rust. **Alternatives**: `forbid` (impossible with the mapping);
`std::fs::File` writes instead of a mapping (a copy of every frame).

## 2026-12-07 Live tests start their own headless sway

**Decision**: the tests that need a compositor are integration tests
(`libwaysip/tests/live.rs`, `waysip/tests/live.rs`) that start a private headless sway
each (pixman, their own runtime directory, at most one per two CPUs across test
processes) and drive it with a virtual pointer (`wayland-protocols-wlr`) and a virtual
keyboard (`wayland-protocols-misc`, a new test-only dependency from the same Smithay
project as `wayland-protocols`). They replace tests that connected to whatever compositor
`WAYLAND_DISPLAY` named, which on a desktop is the user's session; CI starts no
compositor of its own now and sets `WAYSIP_LIVE_TESTS=1` so missing tools fail instead of
skipping. **Why**: tests must never touch the user's session (ARCHITECTURE.md §7.3), and
real selections, Esc and the overlay leaving the screen are only proven against a real
compositor. **Alternatives**: keeping the tests on `WAYLAND_DISPLAY` (they would draw on
and screenshot the user's desktop); `#[ignore]` (CI would never run them). **Cost**: sway
and grim to run them; skipped without.

## 2026-12-07 The live tests' fake compositor is `waysip-wayland`'s `testing` feature

**Decision**: the private headless sway, the virtual pointer and keyboard and `grim`
(the tests' copies of `tests/common` in libwaysip and waysip) move to
`waysip_wayland::testing`, behind a `testing` feature that the crates' tests enable;
`wayland-protocols-misc` and `tempfile` become its optional dependencies.
**Why**: it is the fake for the platform's port, and a fake other crates' tests need is
public in the crate that owns the port (ARCHITECTURE.md §7.7); two copies of 360 lines
would drift. **Alternatives**: a separate test-support crate (one more crate for one
module); the copies. **Cost**: a feature that only tests use.

## 2026-12-07 Click or drag by the compositor's event times

**Decision**: with `-d -o` (`DimensionsOrOutput`), a press and release less than 250 ms
apart (and less than 5 px) is a click and selects the output; the time between them is
taken from the compositor's event timestamps (`waysip_core::Selection::button_released`),
not from waysip's clock when it reads the events. **Why**: the domain has no clock
(ARCHITECTURE.md §1.1), tests drive it with exact times, and a waysip busy drawing can no
longer turn a click into a drag; the golden sessions had to replace a press and release
with a single click for exactly that reason. **Alternatives**: an injected clock port
(still measures when waysip reads, not when the user clicked). **Cost**: none seen; the
thresholds are unchanged.

## 2026-12-07 `BackgroundProvider` takes plain pixels by output name

**Decision**: `WaySip::with_background_provider` takes `Fn(&str) -> Option<Image>`: an
output's name to a `waysip_core::Image` of premultiplied ARGB pixels. It took
`Fn(&WlOutput, &str) -> Option<cairo::ImageSurface>`. **Why**: callers (waysip's
`--freeze`, wayshot) shouldn't need cairo or wayland-client to hand over a screenshot, and
libwaysip no longer depends on either; the `WlOutput` was unused. **Alternatives**:
re-exporting cairo's surface type (ties the public API to cairo's version). **Cost**: a
breaking change of libwaysip's API, in the minor version bump planned (docs/PLAN.md).

## 2026-12-07 waysip has no config file

**Decision**: waysip's `settings/` resolves the flags over the built-in defaults; there is
no config file. **Why**: waysip never had one, slurp has none, and a selection tool is
called from scripts and keybindings that pass the flags they want; adding one is a
feature, not part of the refactor (docs/PLAN.md). **Alternatives**: the template's TOML
config. **Cost**: a user who wants other colours everywhere sets them in each binding.

## 2026-12-07 Bad flag values exit 2

**Decision**: a colour that isn't `#rrggbbaa`, a `-w` that isn't a number and a bad `-a`
exit 2, with the same messages; a canceled or failed selection still exits 1. **Why**:
they are usage errors, which exit 2 (ARCHITECTURE.md §4.3), as clap's own (an unknown or
conflicting flag) already did; a script can tell a typo from an Esc. **Alternatives**:
keeping 1. **Cost**: a script that compared the code to 1 for a bad value sees 2.

## 2026-12-08 Switch `waysip-gui-ui` from cairo/pango to `vello_cpu` and `parley`

**Decision** (the user): replace `cairo-rs`, `pango` and `pangocairo` in `waysip-gui-ui`
with pure-Rust `vello_cpu` (`0.5`, `std` + `text` + `u8_pipeline`, `#![forbid(unsafe_code)]`)
and `parley` (`0.14`, font discovery via `fontique`/`fontconfig`). `DrawError` becomes a
crate-owned enum instead of re-exporting `cairo::Error`; CI and Nix drop `cairo`, `pango`,
and `glib` in favour of `fontconfig` (plus `ttf-dejavu` in CI tests). **Why**: eliminates
the C/GObject/X11 shared-library stack (`ldd` drops from 41 `.so`s to 13 — no `libcairo`,
`libpango`, `libglib`, `libX11`, `libxcb`, `libpixman` or `libsystemd`), removes all FFI
from the design-system crate, and cuts CLI startup latency by 66 % (`5.99 → 2.03 ms`,
`--help` median, 30 interleaved runs) and peak RSS by 46 % (`9.0 → 4.9 MB`).
**Alternatives**: keeping cairo/pango (smaller binary, 1.88 MB, but 41 dynamic C libraries
and FFI); `tiny-skia` + `cosmic-text` (older stack, separate ecosystem from Linebender's
`kurbo`/`peniko`/`parley`/`vello_cpu`). **Cost**: stripped release binary grows from
1.88 MB to 5.33 MB because vector rasterization, shaping (`harfrust`), and Unicode tables
(`icu_*`) are statically linked, and `vello_cpu`/`parley` are still pre-1.0 (`0.5` / `0.14`).

## 2026-12-08 Drop Nix flake and packaging

**Decision** (the user): remove `flake.nix`, `flake.lock`, `nix/package.nix`, and
`nix/shell.nix`. **Why**: avoids maintaining Nix packaging and lockfiles in-repo alongside
upstream nixpkgs. **Alternatives**: keeping `nix/` in-repo. **Cost**: Nix users build from
nixpkgs or Cargo directly.
