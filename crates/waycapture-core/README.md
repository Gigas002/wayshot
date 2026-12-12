# waycapture-core

The domain layer of [wayshot](https://github.com/waycrate/wayshot): pure geometry,
regions, output transforms, SHM pixel format conversion, stride-aware row extraction and
cropping, resize filter planning, slurp geometry parsing, and pixel color formatting.

## Layer and dependencies

`waycapture-core` is the bottom layer ([`crates/README.md`](../README.md)): it has no
Wayland, image-codec, CLI, or IO dependencies, forbids `unsafe` code, and depends only on
`thiserror`. Everything in this crate runs headlessly and deterministically in unit tests.
