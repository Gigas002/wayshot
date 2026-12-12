wayshot(7) "github.com/waycrate/wayshot" "Miscellaneous Information Manual"

# NAME

Wayshot - Screenshot tool for Wayland compositors implementing ext-image-copy-capture-v1

# SYNOPSIS

*wayshot* [_options_] [_output_]

# REGION SELECTION

wayshot selects nothing itself: select a region with *waysip*(1) (or *slurp*(1)) and pass
it as a geometry string in slurp/grim format "_x_,_y_ _width_x_height_":

	wayshot FILE -G "$(waysip)"
	wayshot -G "783,746 177x251"

# CAPTURE FULLSCREEN

Capture all connected outputs:

	wayshot

# CUSTOM FILE PATH AND EXTENSION

	wayshot ../screenshot.png --extension ppm

# SCREENSHOT AND COPY TO CLIPBOARD

	wayshot --stdout | wl-copy

# SCREENSHOT A PARTICULAR DISPLAY

	wayshot -l # list available outputs, pick one name
	wayshot -o eDP-1

# INTERACTIVELY CHOOSE A DISPLAY

	wayshot --choose-output

# CAPTURE A SPECIFIC TOPLEVEL WINDOW

	wayshot --list-toplevels # list active windows, copy the "app_id title" string
	wayshot --toplevel "org.mozilla.firefox Firefox"

# INTERACTIVELY CHOOSE A TOPLEVEL WINDOW

	wayshot --choose-toplevel

# PICK A HEX COLOR CODE, USING IMAGEMAGICK

	wayshot -G "$(waysip -p)" --stdout | convert - -format '%[pixel:p{0,0}]' txt:-|grep -E "#([A-Fa-f0-9]{6}|[A-Fa-f0-9]{3})" -o

# PICK A HEX COLOR CODE WITHOUT USING IMAGEMAGICK

	wayshot -G "$(waysip -p)" --stdout --encoding ppm | tail -c 3 | od -An -tuC | xargs printf '#%02X%02X%02X\n'

# PICK A COLOR, USING IMAGEMAGICK

	wayshot -G "$(waysip -p)" --stdout | convert - -format '%[pixel:p{0,0}]' txt:-

# SHELL COMPLETIONS

Generate and install a completion script for your shell (requires *completions* feature):

*fish*

	wayshot --completions fish | source

*zsh*

	wayshot --completions zsh > ~/.zfunc/\_wayshot

*bash*

	wayshot --completions bash > /etc/bash\_completion.d/wayshot

*elvish*

	wayshot --completions elvish >> ~/.config/elvish/rc.elv

*PowerShell (pwsh)*

	wayshot --completions pwsh >> $PROFILE

*nushell*

	wayshot --completions nushell | save -f ~/.config/nushell/completions/wayshot.nu
	# then source it from env.nu

# AUTHORS

Maintained by Shinyzenith <aakashsensharma@gmail.com>.
For more information about development, see <https://github.com/waycrate/wayshot>.
