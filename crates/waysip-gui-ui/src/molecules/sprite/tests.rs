use super::*;
use crate::canvas::opaque;

fn style() -> Style {
    Style {
        border_text_color: opaque(1.0, 0.0, 0.0),
        ..Style::default()
    }
}

/// The alpha of pixel `(x, y)` of `sprite`.
fn alpha(sprite: &Sprite, (x, y): (i32, i32)) -> u8 {
    let i = ((y * sprite.pixels.0 + x) * 4) as usize;
    (u32::from_ne_bytes(sprite.data[i..i + 4].try_into().unwrap()) >> 24) as u8
}

#[test]
fn a_label_has_its_text_on_a_clear_background() {
    let label = label(&style(), "10,20, 300x200", 1.0).unwrap();
    assert_eq!(label.offset, (-2, -2));
    assert_eq!(
        label.data.len(),
        (label.pixels.0 * label.pixels.1 * 4) as usize
    );
    assert_eq!(alpha(&label, (0, 0)), 0, "the corner is clear");
    let inked = (0..label.pixels.1)
        .flat_map(|y| (0..label.pixels.0).map(move |x| (x, y)))
        .filter(|&p| alpha(&label, p) > 0)
        .count();
    assert!(inked > 20, "the text is drawn ({inked} pixels)");
}

#[test]
fn a_label_at_twice_the_scale_has_twice_the_pixels() {
    let one = label(&style(), "1x1", 1.0).unwrap();
    let two = label(&style(), "1x1", 2.0).unwrap();
    assert_eq!(one.size, two.size);
    assert_eq!(two.pixels, (one.pixels.0 * 2, one.pixels.1 * 2));
}

#[test]
fn a_handle_is_centred_on_its_corner() {
    let handle = handle(&style(), 1.0).unwrap();
    assert_eq!(handle.offset, (-handle.size.0 / 2, -handle.size.1 / 2));
    let centre = (handle.pixels.0 / 2, handle.pixels.1 / 2);
    assert_eq!(alpha(&handle, centre), 255);
    assert_eq!(alpha(&handle, (0, 0)), 0);
}
