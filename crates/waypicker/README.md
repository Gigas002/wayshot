# waypicker

Prints the color of a pixel on a Wayland desktop. It selects nothing itself: the point comes
from the argument, or from stdin, so it combines with a selector through the shell.

```sh
waypicker 100,200                # the pixel at x=100, y=200 of the layout
waysip -p | waypicker -f hex     # click a point
waypicker -f hsl "$(waysip -p)"
```

`waypicker [-f FORMAT] [X,Y]`

- `X,Y`: the point, in logical coordinates of the layout. A slurp geometry (`X,Y WxH`, what
  `waysip -p` prints) gives its top-left corner. Without it, the point is read from stdin.
- `-f`, `--format`: `plain` (default: RGBA, float RGBA and hex on three lines), `hex`
  (`#rrggbb`), `hexalpha` (`#rrggbbaa`), `rgb` (`rgb(r, g, b)`), `rgba`
  (`rgba(r, g, b, a.aa)`) or `hsl` (`hsl(h, s%, l%)`).

On a scaled output, a logical pixel covers several physical ones: the top-left one is read.
The compositor must support `ext-image-copy-capture-v1`.

Exit codes: 0 printed, 1 the capture failed, 2 bad usage (a bad point or format, or no point
on an interactive stdin).

License: GPL-3.0-or-later ([LICENSE](LICENSE)), wayshot's color picker.
