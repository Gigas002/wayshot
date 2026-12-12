# Releasing

Releases are cut by pushing two version tags: `.github/workflows/deploy_waycapture-wayland.yml` and
`deploy_wayshot.yml` do the rest.
An agent prepares a release (steps 1–3) on its own, but tags and pushes only when the user
asks for that.

## 1. Version

Semantic versioning. One version for the workspace (`[workspace.package]` and each
workspace crate's entry in `[workspace.dependencies]`):

```toml
# Cargo.toml
[workspace.package]
version = "1.8.0"

[workspace.dependencies]
waycapture-core = { version = "1.8.0", path = "./crates/waycapture-core" }
waycapture-wayland = { version = "1.8.0", path = "./crates/waycapture-wayland", default-features = false }
```

Then `cargo build` (which updates `Cargo.lock`), `scripts/gates.sh`, and commit
`chore: bump crates to X.Y.Z` with `Cargo.toml` and `Cargo.lock`.

## 2. Changelog

`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com): every change has
already added its line under `## [Unreleased]`. Before a release, read the section as a
user would: one line per change, grouped (Added, Changed, Deprecated, Removed, Fixed,
Security), breaking changes stated as such.

The heading stays `## [Unreleased]` with no date: the maintainer renames it when they
tag. Each deploy workflow takes its GitHub release's notes from the section headed with its
tag without the `v` (`## [1.8.0-waycapture-wayland] - YYYY-MM-DD`, `## [1.8.0-wayshot] - ...`).

## 3. Check the build

```sh
scripts/gates.sh
cargo build --release --locked
cargo publish --workspace --locked --dry-run   # crates.io packaging, nothing uploaded
```

The dry run needs the maintainer's go-ahead like any publish step.

## 4. Tag (the maintainer, or an agent asked to)

```sh
git tag v1.8.0-waycapture-wayland
git push origin v1.8.0-waycapture-wayland
# once deploy_waycapture-wayland.yml has published waycapture-core and waycapture-wayland:
git tag v1.8.0-wayshot
git push origin v1.8.0-wayshot
```

Each workflow builds the workspace in an Arch container, publishes to crates.io with a
token from crates.io's trusted publishing (`rust-lang/crates-io-auth-action`), and turns
the tag into a GitHub release with that version's CHANGELOG section:

- `v*-waycapture-wayland` (`deploy_waycapture-wayland.yml`): `waycapture-core`, then `waycapture-wayland`
  (dependencies first: [`crates/README.md`](../../crates/README.md)'s graph from the bottom up).
- `v*-wayshot` (`deploy_wayshot.yml`): `wayshot`, which needs that `waycapture-wayland` on crates.io.

## Repository settings

| Setting | Used for | Without it |
| ------- | -------- | ---------- |
| crates.io trusted publishing for `waycapture-core`, `waycapture-wayland`, `wayshot` | publishing (`deploy_*.yml`) | the publish job fails before the GitHub release |
| `CODECOV_TOKEN` secret | uploading coverage (`test.yml`) | the upload step fails, the job doesn't |
