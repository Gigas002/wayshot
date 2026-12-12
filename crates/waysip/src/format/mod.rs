//! The output: a selection written in the format `-f` gives (slurp's placeholders).

use waysip_app::{AreaInfo, Position, Size};

#[cfg(test)]
mod tests;

/// The format without `-f`: `x,y WIDTHxHEIGHT`.
pub(crate) const DEFAULT: &str = "%x,%y %wx%h\n";

/// The format of `-i`, which replaces `-f`.
pub(crate) const SCREEN_INFO: &str =
    "Screen : %o %d\nlogic_width: %w, logic_height: %h\nwidth: %L, height: %T\n";

/// `info` in `fmt`: `%x %y %w %h` the selection (or with `screen`, its output) in the
/// layout, `%X %Y %W %H` relative to its output and clipped to it, `%o`/`%l` the output's
/// name, `%d` its description, `%L %T` its mode's size; `%%`, `\\n` and `\\\\` escape.
pub(crate) fn apply(info: &AreaInfo, fmt: &str, screen: bool) -> String {
    let screen_info = info.selected_screen_info();
    let Position { x: sx, y: sy } = screen_info.logical_position();
    // Sizes in i32, like the selection's: one beyond it saturates.
    let int = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let (sw, sh) = (
        int(screen_info.logical_size().width),
        int(screen_info.logical_size().height),
    );
    let Size {
        width: wl_w,
        height: wl_h,
    } = screen_info.physical_size();

    let (x, y, width, height) = if screen {
        (sx, sy, sw.max(1), sh.max(1))
    } else {
        let Position { x, y } = info.left_top_point();
        (x, y, info.width().max(1), info.height().max(1))
    };

    let rel_x = x.saturating_sub(sx);
    let rel_y = y.saturating_sub(sy);
    let rel_width = width.min(sw.saturating_sub(rel_x));
    let rel_height = height.min(sh.saturating_sub(rel_y));

    let out_name = &screen_info.name;
    let out_description = &screen_info.description;

    let mut out = String::with_capacity(fmt.len() * 2);
    let mut chars = fmt.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            match chars.next().unwrap_or('%') {
                '%' => out.push('%'),
                'x' => out.push_str(&x.to_string()),
                'y' => out.push_str(&y.to_string()),
                'w' => out.push_str(&width.to_string()),
                'h' => out.push_str(&height.to_string()),
                'X' => out.push_str(&rel_x.to_string()),
                'Y' => out.push_str(&rel_y.to_string()),
                'W' => out.push_str(&rel_width.to_string()),
                'H' => out.push_str(&rel_height.to_string()),
                'o' | 'l' => out.push_str(out_name),
                'd' => out.push_str(out_description),
                // Length and Tall: the mode's size.
                'L' => out.push_str(&wl_w.to_string()),
                'T' => out.push_str(&wl_h.to_string()),
                other => out.push(other),
            }
        } else if c == '\\' {
            match chars.next().unwrap_or('\\') {
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                other => out.push(other),
            }
        } else {
            out.push(c);
        }
    }
    out
}
