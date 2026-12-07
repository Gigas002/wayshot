# Releasing

Releases are cut by pushing two version tags: `.github/workflows/deploy_libwaysip.yml` and
`deploy_waysip.yml` do the rest.
An agent prepares a release (steps 1–3) on its own, but tags and pushes only when the user
asks for that.

## 1. Version

Semantic versioning. Before 1.0: a breaking change (CLI, config format, library API) bumps
the minor version (`0.3.0` → `0.4.0`), anything else the patch.

The version appears in `[workspace.package]` and in each workspace crate's entry of
`[workspace.dependencies]`; change them all:

```toml
# Cargo.toml
[workspace.package]
version = "0.4.0"

[workspace.dependencies]
libwaysip = { version = "0.4.0", path = "./libwaysip", default-features = false }
waysip-core = { version = "0.4.0", path = "./waysip-core" }
waysip-gui-ui = { version = "0.4.0", path = "./waysip-gui-ui" }
waysip-wayland = { version = "0.4.0", path = "./waysip-wayland" }
```

The Nix package (`nix/package.nix`) reads the same `[workspace.package]` version.

Then `cargo build` (which updates `Cargo.lock`), `scripts/gates.sh`, and commit
`chore: bump crates to 0.4.0` with `Cargo.toml` and `Cargo.lock`.

## 2. Changelog

`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com): every change has
already added its line under `## [Unreleased]`. Before a release, read the section as a
user would: one line per change, grouped (Added, Changed, Deprecated, Removed, Fixed,
Security), breaking changes stated as such.

The heading stays `## [Unreleased]` with no date: the maintainer renames it when they
tag. Each deploy workflow takes its GitHub release's notes from the section headed with its
tag without the `v` (`## [0.4.0-libwaysip] - YYYY-MM-DD`, `## [0.4.0-waysip] - ...`).

## 3. Check the build

```sh
scripts/gates.sh
cargo build --release --locked
cargo publish --workspace --locked --dry-run   # crates.io packaging, nothing uploaded
```

The dry run needs the maintainer's go-ahead like any publish step.

## 4. Tag (the maintainer, or an agent asked to)

```sh
git tag v0.4.0-libwaysip
git push origin v0.4.0-libwaysip
# once deploy_libwaysip.yml has published libwaysip:
git tag v0.4.0-waysip
git push origin v0.4.0-waysip
```

Each workflow builds the workspace in an Arch container, publishes to crates.io with a
token from crates.io's trusted publishing (`rust-lang/crates-io-auth-action`), and turns
the tag into a GitHub release with that version's CHANGELOG section:

- `v*-libwaysip` (`deploy_libwaysip.yml`): `waysip-core`, `waysip-gui-ui`,
  `waysip-wayland`, then `libwaysip`, in that order (dependencies first:
  [`docs/CRATES.md`](../CRATES.md)'s graph from the bottom up).
- `v*-waysip` (`deploy_waysip.yml`): `waysip`, which needs that `libwaysip` on crates.io.

## Repository settings

| Setting | Used for | Without it |
| ------- | -------- | ---------- |
| crates.io trusted publishing for each of the five crates, from this repository's deploy workflows | publishing (`deploy_*.yml`) | the publish job fails before the GitHub release |
| `CODECOV_TOKEN` secret | uploading coverage (`test.yml`) | the upload step fails, the job doesn't |
