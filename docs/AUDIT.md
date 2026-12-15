# Audit

A whole-workspace audit of the wayshot monorepo (2026-12-13, from b89a8de on
`experimental/monorepo`: the 24 crates of waycapture, wayshot, waypicker, waycast,
wayfreeze and waysip) in six parts: bugs (§2), performance (§3), security and robustness
(§4), usability (§5), code quality, tests and project hygiene (§6), and architecture and
layers (§7, against docs/ARCHITECTURE.md and crates/README.md). §8 lists what was left
open, and §9 is the checklist to re-run the audit.

Each finding says what was found, how serious it is, and what was done: **fixed** (with
the commit), **accepted** (with the reason), or **OK** (checked, nothing to do). Every fix
is its own commit, with a regression test that fails without it where one can be written.
The fixes are on `experimental/monorepo` itself (no `chore/audit` branch): the audit is
step 7 of that branch's redo plan (crates/README.md). No version was bumped: every crate
is 0.1.0 by the plan, and none has been released.

Severity: **high** (a crash in normal use, data loss, a broken state, a security hole
reachable by normal input), **medium** (wrong behavior in a reachable case, an ignored
setting, a large waste of time or memory), **low** (hardening, polish, or needs an unusual
setup).

## 1. Method

Read in full: the code added since the last audit (2026-11-18, docs/AUDIT.md's
predecessor covered wayshot and libwayshot): waycapture-kwin, the KDE paths of the `-app`
crates, `waycapture_wayland::list_outputs` and `shm::Image`, wayfreeze-wayland's
`freeze_images`, waycast-wayland's `kwin`, waycast-vulkan, waycast-egl's GL loading.
Skimmed, with targeted searches over all 18,400 non-test lines: every `unwrap`, `expect`,
`panic!` and slice index outside tests; every narrowing `as` cast; every `unsafe` block
(each has its SAFETY comment); IO, clocks and processes in the `-core` crates (none).
waysip's overlay and scene code, waycast-pipewire's stream and waycast-wayland's session
were read in the steps that wrote them this week, not again here.

Findings were reproduced with the release binaries of the base (a worktree of b89a8de)
on private headless compositors: sway (`WLR_BACKENDS=headless`, its own runtime
directory) and KWin 6.8.4 (`kwin_wayland --virtual` on its own `dbus-daemon`). Nothing ran
against the desktop session, its bus or real user files. Checks: `scripts/gates.sh` (fmt,
typos, crate rules, deny, clippy and tests at four feature levels, docs),
`scripts/stress.sh 20`, `scripts/coverage.sh`, and `cargo doc -D warnings` of every crate
without default features.

## 2. Bugs

| Area | Finding | Status |
| ---- | ------- | ------ |
| A region or point on no output | `wayshot -G '5000,5000 10x10'` and `waypicker 5000,5000` said "no outputs supplied" (wayshot after a tracing ERROR line): neither the input nor what was wrong. `Error::RegionOnNoOutput` names the region; waypicker says "no output has the point (5000, 5000)". | Fixed, medium (cbfa9d1) |
| Huge `-G` regions | `wayshot -G '0,0 60000x60000'` makes a canvas of the region's size (here 14 GB), still running after 20 s. Only the user's own command line asks for that (waysip and slurp give regions on the outputs); Now clipped to the outputs' bounding box (the user's decision, DECISIONS.md): a region hanging off the desktop comes out smaller, gaps between outputs stay. | Fixed after the audit, low |
| KWin's image formats | `freeze_images` uploaded KWin's screenshots as XBGR8888, which KWin's `wl_shm` refuses (found by the KWin tests while writing it, before this audit; 969161a). | OK |
| Panics on input | No `unwrap`/`expect` on outside data: the remaining ones are guarded (`compose`'s single image, `strip_opaque_alpha`'s pixel count) or in tests. | OK |

## 3. Performance

Five scenarios on a private 1920x1080 sway, base (b89a8de) / final release binaries,
`scripts/measure.py -n 30` (median, minimum, median peak RSS):

| Scenario | Base | Final | Change |
| -------- | ---- | ----- | ------ |
| `wayshot --encoding png --stdout` | 34.28 ms, 21.9 MB | 33.89 ms, 21.8 MB | -1.1 % |
| `wayshot --encoding qoi -G "100,100 400x300" --stdout` | 14.32 ms, 8.8 MB | 14.18 ms, 8.7 MB | -0.9 % |
| `wayshot --list-outputs` | 2.59 ms, 6.6 MB | 2.49 ms, 6.6 MB | -3.9 % |

No finding changed a hot path; the differences are noise. Not measured here: waysip's
start and drawing (measured this week in Next 3's commit messages) and waycast's frame rate
(not measured since the previous audit).

| Area | Finding | Status |
| ---- | ------- | ------ |

### JPEG XL encoders

wayshot's JPEG XL backends, measured again for jxl-encoder 0.4 (2026-12-15), the same way as
in DECISIONS.md (2026-12-13): three 1920x1080 terminal screenshots (code, a coloured git log,
two windows; 1005 KiB as grim's PNG files, taken in a private headless sway) encoded one after
another per run, at distance 1.0, through the calls wayshot-core makes (`scripts/measure.py`,
10 runs, 5 at effort 9, 1 at lossless 9); time, peak memory, the three files' size. libjxl
uses every core, jxl-encoder one. Every lossless file decodes (`djxl`) to the screenshot
exactly. Lossy PSNR on the git log: effort 3, 33.2 dB (0.3 and 0.4) against 32.7 dB
(libjxl); effort 7, 47.1 dB (0.3), 47.7 dB (0.4), 34.2 dB (libjxl).

Against 0.3, jxl-encoder 0.4 is 15 to 25 % faster at lossy efforts 1 to 7, with less memory,
and makes 16 to 25 % smaller files at efforts 7 and 9. Lossless at efforts 1 and 3 is about
3 s for the three, 6 to 8 times slower than 0.3, for files 2 to 3 times smaller; at 7 and 9
it is 1.5 and 5 times faster, with files 15 to 20 % larger. At the
default (libjxl, lossy 3), libjxl is still about twice as fast as either.

| Mode, effort       | jxl-encoder 0.3          | jxl-encoder 0.4          | libjxl (jpegxl-rs)       |
| ------------------ | ------------------------ | ------------------------ | ------------------------ |
| lossy 1            | 305 ms, 117 MB, 1342 KiB | 234 ms, 100 MB, 1352 KiB | 169 ms, 130 MB, 1133 KiB |
| lossy 3 (default)  | 414 ms, 123 MB, 1020 KiB | 308 ms, 100 MB, 1027 KiB | 174 ms, 132 MB, 1035 KiB |
| lossy 7            | 2.24 s, 206 MB, 250 KiB  | 1.91 s, 110 MB, 211 KiB  | 588 ms, 184 MB, 1008 KiB |
| lossy 9            | 6.28 s, 708 MB, 221 KiB  | 6.61 s, 650 MB, 166 KiB  | 8.37 s, 658 MB, 452 KiB  |
| lossless 1         | 386 ms, 117 MB, 3745 KiB | 2.94 s, 145 MB, 1137 KiB | 38 ms, 25 MB, 1937 KiB   |
| lossless 3         | 531 ms, 164 MB, 2421 KiB | 2.98 s, 144 MB, 1130 KiB | 292 ms, 158 MB, 2037 KiB |
| lossless 7         | 9.44 s, 612 MB, 239 KiB  | 6.36 s, 195 MB, 291 KiB  | 749 ms, 184 MB, 1348 KiB |
| lossless 9 (1 run) | 183 s, 729 MB, 230 KiB   | 34.9 s, 380 MB, 266 KiB  | 3.98 s, 219 MB, 1089 KiB |

## 4. Security and robustness

| Area | Finding | Status |
| ---- | ------- | ------ |
| KWin's pipe | The image is read on a thread while KWin writes; a failed call reports KWin's error before the pipe's. | OK |

## 5. Usability

| Area | Finding | Status |
| ---- | ------- | ------ |
| Missing capture protocol | On a compositor without ext-image-copy-capture (KDE without `kwin`, GNOME), all four capturing binaries said "bind error: the requested global was not found in the registry". Now "Cannot find required wayland protocol: ext_image_copy_capture_manager_v1" (and the output source manager, `wl_shm`). The KDE fallbacks match the named error. | Fixed, medium (2dbbc07) |
| `wayshot --list-outputs` on KDE without `kwin` | Failed with the error above, though listing needs no capture. Now, where capture is missing, the outputs are listed without it (the user's decision: a fallback only, DECISIONS.md). | Fixed after the audit, low |
| wayshot(1) | Named `zwlr_screencopy_v1` "such as sway and river" (no longer used) and listed no `kwin` feature. | Fixed, low (642552b) |
| Bad flags | `--fps 0`, an unknown `-f` format, a bad color: clap or the settings name the value, exit 2. | OK |

## 6. Code quality, tests and hygiene

| Area | Finding | Status |
| ---- | ------- | ------ |
| KWin tests' coverage | The KWin harness cleared the environment, so cargo-llvm-cov never counted the binaries it ran: waypicker-app's KWin source 0.00 → 100.00 %, wayshot-app's 11.11 → 83.33 %, wayfreeze-app's `frozen` 48.91 → 85.87 %. | Fixed, low (d5152a8) |
| Gates | All 13 passed just before the audit (94042c2, one commit before the base, which changed only the KWin harness) and at the end. Each commit in between passed fmt, typos, clippy at three levels, the named crates' tests and the crate rules. | OK |
| Flaky tests | `scripts/stress.sh 20`: 20 x 43 binaries, 0 failures at the base and at the end. | OK |

## 7. Architecture and layers

| Area | Finding | Status |
| ---- | ------- | ------ |
| Crate rules | `scripts/check_crates.py`: 24 crates follow crates/README.md; `EXCEPTIONS.toml` is empty. | OK |
| Domain | No file system, process, network, environment or clock in the `-core` crates. | OK |
| Ports and fakes | Hand-written fakes at the ports (`FakeBackend`, `FakeSource`); no mock library. | OK |
| Docs | READMEs, crates/README.md and DECISIONS.md agree with the code after the fixes above; DECISIONS.md has one correction entry (KWin's frames weren't consumed). | OK |

## 8. Left open

- **A cap on `--fps`**: decided against (DECISIONS.md, 2026-12-13).
- **KWin, not tried live**: a real Plasma session (the `.desktop` grants), and frames from
  KWin's screencast node (no consumer test).

## 9. Re-running the audit

```sh
scripts/gates.sh
WAYSHOT_LIVE_TESTS=1 WAYSIP_LIVE_TESTS=1 WAYSHOT_KWIN_TESTS=1 scripts/stress.sh 20
LLVM_COV=/usr/bin/llvm-cov LLVM_PROFDATA=/usr/bin/llvm-profdata scripts/coverage.sh
for c in $(ls crates | grep -v '\.'); do RUSTDOCFLAGS='-D warnings' cargo doc -q --no-deps -p $c --no-default-features; done
# On a private headless sway with one 1920x1080 output, base and final release builds:
scripts/measure.py -n 30 "base=$BASE/wayshot --encoding png --stdout" "final=target/release/wayshot --encoding png --stdout"
scripts/measure.py -n 30 "base=$BASE/wayshot --encoding qoi -G '100,100 400x300' --stdout" "final=target/release/wayshot --encoding qoi -G '100,100 400x300' --stdout"
scripts/measure.py -n 30 "base=$BASE/wayshot --list-outputs" "final=target/release/wayshot --list-outputs"
```
