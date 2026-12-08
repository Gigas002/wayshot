# Plan: wayshot

## Goal

Bring wayshot onto the layered architecture of [ARCHITECTURE.md](ARCHITECTURE.md) (§0,
"Migration pending"): remove `waymirror-egl`, extract the headless domain into
`wayshot-core`, refactor `libwayshot` into directory modules with private headless sway
live tests, refactor `wayshot` into the template's slim-`main` / `Settings` / port-based
modules with `thiserror` and `examples/config.toml`, unify the workspace version to
`1.8.0`, and audit the migrated codebase. Done when §0 lists no pending item, `docs/AUDIT.md`
has the post-migration audit, and `scripts/gates.sh` + `scripts/stress.sh 20` pass.

## Decisions

Asked (the user, 2026-12-08, QA selector): remove `waymirror-egl` completely; full layering
(`wayshot-core` + `libwayshot` + `wayshot`) at repo root with `docs/CRATES.md`; unify all
workspace crates under one version (`1.8.0`); template CI in `archlinux:latest` keeping
`deploy_libwayshot.yml`, `deploy_wayshot.yml`, Nix flake and Makefile; keep `libwaysip`
on crates.io `0.7`; template CLI conventions (exit code 2 on bad config/usage,
`--no-config`), keep PNG default level 3 and existing default features. Details in
[DECISIONS.md](DECISIONS.md).

## Interface

CLI flags and TOML config stay compatible with 1.7.1, plus:

- `--no-config` skips loading the default config file (ARCHITECTURE.md §3.3).
- Bad usage and bad config files exit `2` (previously `1`); runtime/capture failures exit `1`.
- Default PNG compression is level `3` (from November audit `782ecb1`).

## Architecture

| Crate | Module | Responsibility |
| ----- | ------ | -------------- |
| `wayshot-core` | `error/`, `region/`, `transform/`, `pixel/`, `geometry/`, `color/` | Headless domain (BSD-2-Clause, `#![forbid(unsafe_code)]`, zero Wayland/IO): regions, embedded/crop math, output scale, 8 transforms, SHM pixel conversion & stride row extraction, resize filter selection, slurp geometry parser, color formatting/HSL |
| `libwayshot` | `error/`, `output/`, `region/`, `screencopy/`, `dispatch/`, `image_util/`, `egl/`, `screencast/`, `connection/`, `testing/` | Wayland capture platform (BSD-2-Clause) over `wayshot-core`: ext-image-copy, wlr-screencopy, xdg-output, foreign-toplevel, dmabuf/GBM, EGL, screencast, layer-shell freeze, and private headless sway harness (`testing` feature) |
| `wayshot` | `cli/`, `config/`, `settings/`, `logger/`, `error/`, `app/`, `encoding/`, `listing/`, `color_picker/`, `selector/`, `clipboard/`, `notification/`, `completions/` | Slim CLI frontend (GPL-3.0-or-later): `main` parses, resolves `Settings`, starts logger, runs `app::run` over `Backend` port writing to `impl Write` |

## Milestones and steps

Each step is one commit that leaves `scripts/gates.sh` green.

### 1. Template structure and migration

- [x] 1.1 Remove `waymirror-egl` and `waymirror` example; update `Cargo.lock` (`8303288`).
- [x] 1.2 Adopt template docs, scripts, gates, `docs/CRATES.md`, `deny.toml`, `examples/config.toml` and CI workflows; centralize `[workspace.dependencies]`.
- [x] 1.3 Live tests in a private headless sway (`libwayshot`'s `testing` feature), never touching `WAYLAND_DISPLAY`.
- [x] 1.4 `wayshot-core`: extract headless domain (regions, crop/scale, transforms, pixel conversion, resize filter, slurp geometry parser, color formatting) with sibling unit tests.
- [x] 1.5 Refactor `libwayshot` onto `wayshot-core` in directory modules with sibling `tests.rs`, workspace lints (`missing_docs`, `unsafe_code = "deny"`), documented public API.
- [x] 1.6 Refactor `wayshot` binary into template modules (`cli/`, `config/` with `--no-config`, `settings/`, `logger/`, `error/` without `eyre`, `app/` over ports + `Write`, exit codes `0`/`1`/`2`), tested `examples/config.toml`, isolated `tests/cli.rs` and `tests/live.rs`.
- [x] 1.7 Unify workspace version to `1.8.0`, update READMEs, man pages, CHANGELOG, and `deploy_libwayshot.yml` (`wayshot-core` then `libwayshot`).

### 2. Audit

- [x] 2.1 Audit (`docs/agents/AUDIT.md`) → `docs/AUDIT.md`, a new 2026-12-08 section.

## Progress

- 1.1 (`8303288`): removed `waymirror-egl`, `libwayshot/examples/waymirror.rs`, `gl_loader` / `CECILL-2.1` exception, and updated `Cargo.lock` (dropping yanked `pin-project-lite 0.2.18`).
- 1.2 (`94f8147`): adopted template docs, crate rules, scripts, gates, `examples/config.toml`, centralized `[workspace.dependencies]`, and template CI workflows.
- 1.3 (`ecbd121`): live tests run in a private headless sway via `libwayshot`'s `testing` feature; dropped `RUSTSEC-2024-0436` ignore from `deny.toml`.
- 1.4 (`385efca`): added `wayshot-core` headless domain crate (`#![forbid(unsafe_code)]`).
- 1.5 (`efa24bc`): refactored `libwayshot` onto `wayshot-core` in directory modules with sibling `tests.rs` and workspace lints (`missing_docs`, `unsafe_code = "deny"`).
- 1.6 (`9110c16`): refactored `wayshot` binary into template directory modules with `Backend` port + `impl Write`, dropped `eyre` in favor of `thiserror`, added `--no-config` and exit code `2` on usage/config errors, fixed `build.rs` scdoc synchronization, and enabled `[lints] workspace = true`.
- 1.7 (`4e82ae6`): unified all workspace crates (`wayshot-core`, `libwayshot`, `wayshot`) to `1.8.0`, updated `deploy_libwayshot.yml` (`wayshot-core` then `libwayshot`), `test.yml` codecov matrix, READMEs, man pages, and `CHANGELOG.md`.
- 2.1 (`4fb0f20`, `f63b52e`, `943e364`): completed post-migration audit of `wayshot` and recorded findings, benchmarks, protocol balance, and coverage in `docs/AUDIT.md`.
