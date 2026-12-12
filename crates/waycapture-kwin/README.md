# waycapture-kwin

The capture port on KDE: KWin's `org.kde.KWin.ScreenShot2` over D-Bus. `KWin::capture`
takes a screenshot of a `Target` (a screen by name, an area of the layout, the active
window, a window by handle, or the whole workspace) at the outputs' own resolution, with
or without the cursor, and reads it raw from a pipe KWin writes to: a `Shot` (format,
size, stride, scale, bytes) that `into_frame` makes a `waycapture_core::Frame`.

KWin can restrict ScreenShot2 to installed programs whose `.desktop` file has
`X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2`: binaries built with `kwin`
ship one.

With `testing`, a private headless KWin (`kwin_wayland --virtual`) on a private
`dbus-daemon` for live tests: they skip without either, unless `WAYSHOT_KWIN_TESTS=1`.

| Module | What |
| ------ | ---- |
| `kwin` | `KWin`, `Target`, `Shot`: one ScreenShot2 call a screenshot, the image read from a pipe |
| `format` | KWin's image formats (`QImage::Format`) as frame formats |
| `error` | `Error` |
| `testing` | The private headless KWin (`testing` feature) |

License: BSD-2-Clause ([LICENSE](LICENSE)).
