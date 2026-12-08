# Plan: waysip

## Goal

Bring waysip onto the layered architecture of [ARCHITECTURE.md](ARCHITECTURE.md) (§0,
"Migration pending"): the domain, the Wayland connection and the look in crates of their
own, the overlay as a library over ports, the binary in the template's modules. What a user
sees stays the same: the overlay pixel for pixel, the printed geometry, the flags. Done when
§0 lists no pending item and `scripts/gates.sh`, with the `crates` gate, passes.

## Decisions

Asked (the user, 2026-12-07, QA selector): the full layering, with libwaysip's public API
free to change (a minor version bump); libwaysip stays the overlay library that wayshot's
selector runs, over three new crates (`waysip-core`, `waysip-gui-ui`, `waysip-wayland`); the
template's changelog and versioning rules; the template's CI, keeping the deploy workflows
and the Nix flake.

Chosen (details in [DECISIONS.md](DECISIONS.md)), each open to the owner's veto:

- **No config file**: waysip has none (slurp has none either); `settings/` resolves the
  flags over the defaults. Adding one would be a feature, not part of this refactor.
- **Exit code 2 for bad usage**: a bad colour, size or aspect ratio exits 2, as clap's own
  usage errors already do (ARCHITECTURE.md §4.3); today they exit 1. A failed or canceled
  selection still exits 1.
- **Click or drag by the compositor's timestamps**: `-d -o` tells a click from a drag by
  the time between press and release as the compositor stamped them, not by waysip's own
  clock when it reads them. The same 250 ms and 5 px; no clock in the domain, and a busy
  waysip can't turn a click into a drag.
- **`BackgroundProvider` takes plain pixels**: `--freeze`'s backdrops reach libwaysip as an
  ARGB image of its own type, keyed by the output's name, so callers don't need cairo or
  wayland-client.
- **One version for every crate**: today libwaysip (0.7.1) and waysip (0.7.0) differ; the
  five crates share the workspace's version from 0.8.0 (ARCHITECTURE.md §13).

## Interface

Unchanged ([README.md](../README.md)), except the exit code of bad flag values (above).

## Architecture

| Crate | Module | Responsibility |
| ----- | ------ | -------------- |
| waysip-core | `geometry/` | `Position`, `Size`, `BoxInfo` and its parser |
| waysip-core | `style/` | `Color` (with its hex parser) and `Style` |
| waysip-core | `selection/` | The selection's state machine: modes, the drag, the aspect ratio, predefined boxes, editing the corners, click or drag; what is selected (`AreaInfo`) |
| waysip-core | `output/` | An output as plain values: name, description, logical position and size, mode size, scale |
| waysip-core | `image/` | `--freeze`'s screenshot as plain premultiplied ARGB pixels |
| waysip-wayland | `connection/`, `outputs/`, `overlay/`, `buffer/`, `cursor/`, `input/` | The connection and its globals, outputs with xdg-output, one layer surface per output, shm buffers (the one `unsafe` map), the cursor shape or theme, pointer and keyboard as plain events |
| waysip-gui-ui | `tokens/`, `atoms/`, `molecules/` | The look on a cairo canvas from plain values: the backdrop, the selection, handles, label, boxes, the output panel |
| libwaysip | `ui/` | The loop over the `Overlay` port (events, outputs, canvases, frames, cursor) |
| libwaysip | `screens/selector/` | State and what input does; `view_model/` (per output: backdrop, boxes, selection, handles, label, panel, damage); `view/` (the design system) |
| libwaysip | `waysip/` | `WaySip`, the builder, and running a selection |
| waysip | `cli/`, `settings/`, `logger/`, `app/`, `format/`, `boxes/`, `freeze/`, `completions/` | The command line in the template's modules; `app::run` writes to a `Write` and returns an exit code |

**Crate rules**: [CRATES.md](CRATES.md) grows the three crates as each lands.

**Screens**: one, the selector.

```text
selector: from start to a selection or Esc, on every output at once
┌ output ───────────────────────────────┐
│ ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░ │   ░ the backdrop (-b), or the frozen screenshot
│ ░░░┌──────────────┐░░░░░░░░░░░░░░░░░░ │   the selection (-s fill, -c border)
│ ░░░│              │░░░░░░░░░░░░░░░░░░ │
│ ░░░└──────────────┘ 100,100, 300x200░ │   the label (-c, -F, -S), below-right
│ ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░ │
└───────────────────────────────────────┘
view model: per output a backdrop, boxes, the selection rectangle and its handles, the
label's text and place, or the output panel (-o, -i); the area to repaint
design system: atoms backdrop, rect, handle, label; molecules selection, output panel
```

**Features**: as today (`logger`, `completions`, `freeze`, `frame-limit`, `benchmark`).

**Dependencies**: no new ones.

## Risks and unknowns

| Risk | Check | Decides |
| ---- | ----- | ------- |
| The split changes what is drawn or printed | 25 scripted sessions (every mode, predefined boxes, aspect ratios, editing, Esc, styles, two outputs with one at scale 2, `--freeze`, bad flags) in a private headless sway driven by a virtual pointer and keyboard: every frame captured with `grim` (133), stdout, stderr, exit code, and the overlay gone afterwards; before and after. The baseline repeats exactly over two runs | Nothing lands until they're identical (bar the exit code of bad flags) |
| Partial redraws depend on timing | The frames are captured 150 ms after each input, after the frame callback | Same |
| The live tests reach the desktop's compositor | They start a private headless sway (step 1.2) | Never run them against `WAYLAND_DISPLAY` |

## Milestones and steps

Each step is one commit that leaves `scripts/gates.sh` green.

### 1. The layered architecture

- [x] 1.1 The template's rules, docs, scripts, gates and CI (609f49d).
- [x] 1.2 Live tests in a private headless sway, never the environment's compositor; CI
      no longer starts one.
- [x] 1.3 `waysip-core`: geometry, style, the selection's state machine, outputs as plain
      values.
- [x] 1.4 `waysip-gui-ui`: the drawing on a canvas from plain values.
- [x] 1.5 `waysip-wayland`: the connection, outputs, overlay surfaces, buffers, cursor
      and input as events; a live test.
- [x] 1.6 libwaysip on the three crates: `ui/` over the `Overlay` port,
      `screens/selector` as state + view model + view, `WaySip`; fakes; its public items
      documented; the old `state`, `dispatch` and `render` go. Done when the sessions are
      identical.
- [x] 1.6.1 Fix: in output mode each output's panel shows its own name and description,
      and each surface is drawn once a frame; a regression test.
- [x] 1.7 waysip: slim `main`, `cli/`, `settings/`, `logger/`, `app/` writing to a
      `Write`, exit codes; integration tests with a temp `HOME`.
- [x] 1.8 Docs: crate READMEs, CHANGELOG (with the
      November audit's fixes), the deploy workflows publish the new crates in order, one
      version, 0.8.0.

### 2. Audit

- [x] 2.1 Audit (docs/agents/AUDIT.md) → docs/AUDIT.md, a new section.

## Progress

- 1.1 609f49d.
- 1.2 (4ed4921): libwaysip's live tests run seven real selections through `WaySip` (a drag, Esc, an
  output, a point, a predefined box, an edited selection, a drag across two outputs) and
  check the overlay leaves the screen while the caller keeps the connection; waysip's run
  the binary (a drag, Esc, `-i`, `--freeze`). They replace five tests that used
  `WAYLAND_DISPLAY` and one `--freeze` capture test.
- Plan change before 1.3: the three crates are built first, each with its own tests, and
  libwaysip moves onto them in one step (1.6), instead of each step rewiring libwaysip and
  its 1,200 lines of dispatch tests only for the next step to replace them.
- 1.3 (ec4ca66): `Selection` takes the rules of `state.rs` and `dispatch.rs` as plain events (pointer
  entered, moved, button pressed or released at a time, key), returning whether a redraw
  is due where the old code asked for a frame. `ScreenInfo` no longer holds the
  `WlOutput`. Not used by libwaysip yet.
- 1.4 (09efbda): `Canvas` draws a `Frame` (the repaint area, boxes, the selection's corners, handles,
  the label and where it goes) or a `Panel`, with the same cairo calls in the same order as
  `render.rs`: the context's operator and line width carry from one call to the next, and
  the look depends on it (the selection replaces the backdrop's pixels; a box's outline
  takes the line width the last frame left). The label's measure and the margins come from
  it, for the view model's repaint area. `waysip_core::Image` carries `--freeze`'s pixels.
  Not used by libwaysip yet.
- 1.5 (fd1f656, the tests' move eae6073): `Overlay` holds what `lib.rs`, `state.rs` and `dispatch.rs` did with Wayland:
  binding the globals in the same order, outputs with xdg-output, a layer surface per
  output, buffers (`make` builds the caller's canvas over each, as `draw_ui` painted the
  backdrop), configures, buffer releases, frame callbacks, the cursor, teardown. Dispatch
  only queues events; their requests are made when the caller takes them
  (`next_event`), so the frame-pending flag, the cursor's serial and its cache change in
  the order the old dispatch changed them. The live tests' sway becomes its `testing`
  feature (ARCHITECTURE.md §7.7: a fake other crates need is public in the crate that owns
  the port). Found on the way: in output mode, `redraw()` draws every surface once per
  output, each pass with that output's name, so the panel shows the last output's name and
  description, not its own; 1.6 keeps that (the sessions must match), the step after fixes
  it with a regression test.
- 1.6 (cb1eb46): libwaysip is `waysip/` (the builder), `ui/` (the loop over the `Port`, a fake in
  `testing.rs`) and `screens/selector/` (`Selector` with the selection and what each
  output last painted; `view_model` computes the panel or the frame with its repaint area
  exactly as `render.rs` did; `view` draws it with waysip-gui-ui). The 25 sessions are
  identical: 133 frames, stdout, stderr, exit codes, the overlay gone afterwards. Two
  things the old code did that the split nearly lost, both kept and tested: the loop
  handles the rest of the batch the last event came in (a drag across outputs only enters
  the second output with the release, so the selection's output comes from that enter);
  the cursor is chosen at the new pointer position against the rectangle before the move.
  Connection errors now name their cause ("cannot connect to the compositor: ..."
  instead of "Failed to initialize app state").
- 1.6.1: the sessions differ only where intended: `output` (two outputs, the pointer on
  HEADLESS-2) showed "HEADLESS-1" over the position 1280, 0 and now shows "HEADLESS-2";
  every other session and frame is unchanged. Those sessions are the reference for the
  steps after.
- 1.7: `main` parses, resolves `Settings` (bad values are `UsageError`s, exit 2), starts
  the logger and calls `app::run`, which takes stdin, the compositor (a port, `Compositor`,
  faked in its tests) and the two writers; the outcome becomes the exit code in `main`
  only. Modules `cli/`, `settings/`, `logger/`, `app/`, `format/`, `boxes/`, `bench/`,
  `freeze/`, `completions/`, each with a sibling `tests.rs`. `tests/cli.rs` runs the binary
  with an empty environment, a temp `HOME` and runtime directory, and replaces
  `cli_integration.rs` (which only removed `WAYLAND_DISPLAY`). The sessions differ from
  1.6.1 only in `bad-aspect` and `bad-color`, exit 1 to 2, messages unchanged. Found on the
  way and fixed with regression tests: unreadable stdin with `-r` (not UTF-8) panicked,
  exit 101; a closed stdout panicked in `print!`. §0's Migration pending is empty.
- 1.8: the November audit's fixes have changelog lines; the five crates take
  `[workspace.package]`'s version, 0.8.0; `deploy_libwaysip.yml` publishes the three new
  crates before libwaysip; RELEASE.md describes the two tags. libwaysip and waysip keep the
  root README (crates.io shows it for both); the three new crates have their own. Found on
  the way: `nix/package.nix` read the version from `[workspace.package]`, which upstream
  emptied in ef3d3b8; one workspace version restores it (Nix isn't installed here, so the
  flake wasn't evaluated).
- 2.1 (`67c1d86`, `e688202`, `b99aa24`, `3a0586d`, `11fad83`, `6745db0`): post-migration
  audit completed and recorded in `docs/AUDIT.md`. Updated yanked `pin-project-lite` and
  centralized `[workspace.dependencies]`; fixed `-a` + `-e` corner aspect ratio, invalid
  `-w`/`-S`/box/bench inputs, `Overlay` drop cleanup, hot-plugged outputs, startup
  roundtrips (3 → 2), `LLVM_PROFILE_FILE` forwarding (coverage 90.59 % → 92.99 % lines,
  0 stray `.profraw`), CI codecov matrix, and README. All gates and `stress.sh 20` pass.
