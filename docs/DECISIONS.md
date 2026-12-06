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
`deploy_libwaysip.yml`, `deploy_waysip.yml` and the Nix flake stay. Jobs that compile run in
`archlinux:latest`, as before, for cairo, pango and wayland. **Why**: CI runs the same
commands as `scripts/gates.sh`, so a green gate locally means a green CI. **Alternatives**:
keeping the old workflows and adding the crates gate (CI and the gates would drift).

## 2026-12-07 `unsafe` denied, not forbidden

**Decision**: the workspace denies `unsafe_code` instead of forbidding it, and the one
`unsafe` block, mapping the overlay's shared-memory file, allows it in place with its
safety reason. **Why**: the compositor reads the overlay from that memory, and mapping a
file is `unsafe` in Rust. **Alternatives**: `forbid` (impossible with the mapping);
`std::fs::File` writes instead of a mapping (a copy of every frame).
