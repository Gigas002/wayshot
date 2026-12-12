# wayfreeze

Freezes the screen of a Wayland desktop: every output shows a capture of itself, taken as
wayfreeze starts, until the command it runs exits. It selects and captures nothing else, so
it combines with other tools through the shell:

```sh
wayfreeze -- sh -c 'wayshot -G "$(waysip)"'   # select an area of a frozen screen
wayfreeze -- sh -c 'waysip -p | waypicker'    # pick a color from a frozen screen
```

`wayfreeze [-- COMMAND [ARGS]...]`

- With a command: freezes, runs it (stdin, stdout and stderr are its own), unfreezes when it
  exits, and exits with its status (128 + the signal when a signal ended it). wayfreeze
  prints nothing of its own, so the command's output stays clean.
- Without one: freezes until it is killed or its stdin closes, and prints `ready` on
  stdout once frozen, for a script to wait on.

The captures are shown as they are, never read or converted: GPU buffers (dmabuf) when the
compositor names its device, shared memory otherwise. The compositor must support
`ext-image-copy-capture-v1` and `wlr-layer-shell-unstable-v1`. Built with `kwin`, wayfreeze
freezes KDE too, which has no ext-image-copy-capture: KWin's ScreenShot2 sends images, which
are copied into shared memory (install `data/wayfreeze.desktop` to
`/usr/share/applications`: KWin may answer only programs it grants).

Exit codes: the command's; 0 when unfrozen without one; 1 when freezing or starting the
command failed; 2 bad usage.

License: BSD-2-Clause AND MIT ([LICENSE](LICENSE)): libwayshot's and waysip's freeze.
