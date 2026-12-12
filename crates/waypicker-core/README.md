# waypicker-core

The domain layer of waypicker: the `Color` of a pixel, its output formats (`plain`, `hex`,
`hexalpha`, `rgb`, `rgba`, `hsl`) and the RGB → HSL conversion; the point to pick, parsed
from `X,Y` or a slurp geometry (`X,Y WxH`, as `waysip -p` prints); and the family's port,
`PixelSource`, which `waypicker-app` implements over Wayland. No IO.

License: BSD-2-Clause ([LICENSE](LICENSE)), wayshot-core's color formatting.
