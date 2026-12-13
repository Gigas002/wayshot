wayshot(1) "github.com/waycrate/wayshot" "General Commands Manual"

# NAME

Wayshot - Screenshot tool for Wayland compositors implementing ext-image-copy-capture-v1

# SYNOPSIS

*wayshot* [_options_] [_output_]

# ARGUMENTS

*output*,
	Location to send captured screenshot to, it can be of the following types:
		1. A directory, image outputs will be saved in the default format "wayshot-yyyy-mm-dd-hh-mm-ss.png"

		2. A path (Encoding is automatically inferred from the extension).

	_FILE_ is a path only: '-' is an error naming *--stdout*. Outputs given on the command
	line (_FILE_, *--stdout*) replace the config's *[base] file* and *[base] stdout*.

# OPTIONS

*-h*,
	Print concise help messages and quit.

*--help*,
	Print full help message and quit.

*-V*, *--version*
	Print version information.

## Query (print info, then exit — no screenshot is taken)

*-l*, *--list-outputs*
	List all connected output names. The three output listings work on any compositor
	with xdg-output, even one wayshot can't capture on.

*--list-outputs-json*
	List all connected outputs with their name, description, size, and position
	in JSON format.

*--list-outputs-info*
	List all connected outputs with their name, description, size, and position.

*--list-toplevels*, *--list-windows*
	List all active toplevel windows, with app_id, title and identifier

*--list-toplevels-json*
	List all active toplevel windows, with app_id, title and identifier in JSON
	format.

## Capture target (what to capture)

*-G*, *--geometry-string* <_GEOMETRY_>
	Capture the fixed region described by _GEOMETRY_, a string in slurp/grim format
	"_x_,_y_ _width_x_height_" (e.g. "100,200 300x400"). Coordinates may be negative, as on
	outputs placed left of or above the origin (e.g. "-1920,0 1920x1080"). The region is
	clipped to the bounding box of all outputs: a part beyond every output is left out, while
	gaps between outputs inside that box stay, transparent.
	Compatible with the output of *waysip*(1) and *slurp*(1). Example: *wayshot -G "$(waysip)"*

*-o*, *--output <OUTPUT>*
	Capture a specific output/display by name. Use *--list-outputs* to discover names.

*--choose-output*
	Present a fuzzy selector for output/display selection.

*--toplevel <Identifier>*, *--window <Identifier>*
	Capture a specific toplevel window identified by its "identifier" string.
	Use *--list-toplevels* to discover available strings.

*--choose-toplevel*, *--choose-window*
	Present a fuzzy selector for toplevel/window selection.

## Capture options (how to capture)

*-c*, *--cursor*
	Include the cursor in the screenshot.

*--delay* _MS_
	Wait _MS_ milliseconds before taking the screenshot. No delay when omitted.
	Config: *[base] delay* (see wayshot(5)).

## Output options (where/how to save the image)

*--encoding*, *--extension*, *--format*, *--file-format <FILE_EXTENSION>*
	Set the image encoder. Without this option, encoding is either inferred from the *output*
	filename or defaults to png.
	Valid arguments:
		- png (default)
		- jpg _(requires_ *jpeg* _feature, enabled by default)_
		- ppm _(requires_ *pnm* _feature)_
		- qoi _(requires_ *qoi* _feature)_
		- webp _(requires_ *webp* _feature, enabled by default)_
		- avif _(requires_ *avif* _feature)_
		- jxl  _(requires_ *jxl-libjxl* _feature, enabled by default, or_ *jxl*_)_

*--stdout*
	Write the encoded image to stdout. Without _FILE_ no file is saved; with _FILE_ both are
	written (*wayshot out.png --stdout*).

*--file-name-format <FORMAT>*
	Format string for the output file name (strftime). Refer to jiff's strftime rules:
	https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html
	An unknown directive is an error.

	Example: --file-name-format "%Y_%m_%d-%H_%M_%S"

	Default: wayshot-%Y_%m_%d-%H_%M_%S

## Notification options

*--silent*, *--no-notifications*
	Suppress the desktop notification after a screenshot.

	_Requires the_ *notifications* _feature._

## Global options

*--config <PATH>*
	Path to the config file. Defaults to:

	- *$XDG_CONFIG_HOME/wayshot/config.toml*
	- *$HOME/.config/wayshot/config.toml* when *$XDG_CONFIG_HOME* is unset
	- Built-in defaults when no file is found

	Conflicts with *--no-config*.

	Example: *wayshot --config config.toml*

*--no-config*
	Ignore the default configuration file and use built-in defaults. Conflicts with *--config*.

*--log-level <LOG_LEVEL>*
	Log level written to stderr.
	Possible values: trace, debug, info, warn, error

	Default value: info

	_Requires the_ *logger* _feature (enabled by default)._

# FEATURES

JPEG XL has two backends: *jxl-libjxl* (the system libjxl) and *jxl* (jxl-encoder); with
both on, *jxl-libjxl* is used.

Wayshot supports optional Cargo features. On by default: *jpeg*, *webp*, *jxl-libjxl* and *logger*;
add others with *--features*, or build a reduced set with *--no-default-features*:

	cargo build --no-default-features --features logger

Available features: *avif*, *completions*, *jpeg*, *jxl*, *jxl-libjxl*, *kwin*, *logger*, *notifications*, *pnm*, *qoi*, *webp*

With *kwin*, wayshot captures on KDE, which has no ext-image-copy-capture-v1, through
KWin's ScreenShot2 D-Bus interface; KWin lists no windows there, so *--list-toplevels* is
empty and *--choose-toplevel* fails. KWin may answer only programs whose .desktop file
grants it: *make install FEATURES=kwin* installs one.

# EXIT STATUS

*0*
	Success (or stdout closed with `BrokenPipe`).

*1*
	Runtime error (Wayland connection/capture failure, unknown output/toplevel, encoding or I/O error).

*2*
	Invalid CLI usage, invalid *--geometry-string* or *--file-name-format*, or missing/invalid config file.

# SEE ALSO
	- wayshot(5)
	- wayshot(7)

# AUTHORS

Maintained by Shinyzenith <aakashsensharma@gmail.com>.
For more information about development, see <https://github.com/waycrate/wayshot>.
