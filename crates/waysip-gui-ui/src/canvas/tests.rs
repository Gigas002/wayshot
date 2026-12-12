use vello_cpu::kurbo::Rect;

use super::*;
use crate::atoms::{BLEND_COPY, set_color};

const BLUE: u32 = 0xff0000ff;

#[test]
fn it_starts_as_its_buffer_was() {
    let len = Canvas::stride(20).unwrap() as usize * 10;
    let canvas = Canvas::new(
        BLUE.to_ne_bytes().repeat(len / 4),
        (20, 10),
        1.0,
        Style::default(),
    )
    .unwrap();
    assert_eq!(canvas.count([0, 0, 20, 10], |px| px == BLUE), 200);
}

#[test]
fn the_buffer_must_hold_the_pixels() {
    let err = Canvas::new(vec![0u8; 20 * 4 * 9], (20, 10), 1.0, Style::default()).unwrap_err();
    assert_eq!(
        err.to_string(),
        "a 20x10 canvas needs 800 bytes, the buffer has 720"
    );
    assert!(Canvas::new(vec![0u8; 8], (-1, 1), 1.0, Style::default()).is_err());
    assert_eq!(Canvas::stride(20), Some(80));
    assert_eq!(Canvas::stride(-1), None);
}

/// At scale 2 the buffer has twice the pixels each way and drawing stays in logical
/// coordinates: a 1x1 logical square covers 2x2 pixels.
#[test]
fn drawing_is_scaled_to_the_buffer() {
    let canvas = test_canvas((20, 20), 2.0, Style::default());
    canvas.render_region([0, 0, 20, 20], |ctx, _| {
        ctx.set_blend_mode(BLEND_COPY);
        set_color(ctx, opaque(1.0, 0.0, 0.0));
        ctx.fill_rect(&Rect::new(5.0, 5.0, 6.0, 6.0));
    });
    for (x, y) in [(10, 10), (11, 11)] {
        assert_eq!(canvas.pixel(x, y), 0xffff0000, "{x},{y}");
    }
    assert_ne!(canvas.pixel(12, 12), 0xffff0000);
    assert_ne!(canvas.pixel(9, 9), 0xffff0000);
}

/// An out-of-range font size is clamped to a finite pixel size rather than overflowing.
#[test]
fn extreme_font_size_is_clamped() {
    assert!(font_size_px(i32::MAX).is_finite());
    assert!(font_size_px(i32::MIN) > 0.0);
    let style = Style {
        font_size: i32::MAX,
        ..Style::default()
    };
    let canvas = test_canvas((20, 20), 1.0, style);
    let (w, h) = canvas.measure_label("10x10");
    assert!(w > 0 && h > 0);
}

/// A file of the system's default sans-serif font, if there is one.
fn a_system_font_file() -> Option<PathBuf> {
    use parley::fontique::SourceKind;
    let mut cx = FontContext::new();
    let family = cx
        .collection
        .generic_families(GenericFamily::SansSerif)
        .next()?;
    let info = cx.collection.family(family)?;
    info.fonts()
        .iter()
        .find_map(|font| match font.source().kind() {
            SourceKind::Path(path) => Some(path.to_path_buf()),
            SourceKind::Memory(_) => None,
        })
}

#[test]
fn a_font_name_with_a_slash_is_a_file() {
    assert_eq!(
        font_file("/usr/share/fonts/a.ttf"),
        Some(Path::new("/usr/share/fonts/a.ttf"))
    );
    assert_eq!(font_file("fonts/a.ttf"), Some(Path::new("fonts/a.ttf")));
    assert_eq!(font_file("DejaVu Sans"), None);
}

#[test]
fn a_font_file_alone_shapes_the_label() {
    let Some(path) = a_system_font_file() else {
        eprintln!("skipped: no sans-serif font file");
        return;
    };
    let (cx, family) = load_font_file(&path).expect("the system's own font loads");
    assert!(!family.is_empty());
    let mut cx = cx;
    assert_eq!(
        cx.collection.family_names().count(),
        1,
        "that file's family alone"
    );
    let style = Style {
        font_name: path.to_string_lossy().into_owned(),
        ..Style::default()
    };
    let (w, h) = test_canvas((1, 1), 1.0, style).measure_label("10,20, 300x200");
    assert!(w > 0 && h > 0, "{w}x{h}");
}

/// A font file that can't be read falls back to the system's sans-serif.
#[test]
fn a_missing_font_file_falls_back_to_sans() {
    let missing = Style {
        font_name: "/nonexistent/font.ttf".to_string(),
        ..Style::default()
    };
    let sans = Style {
        font_name: "sans".to_string(),
        ..Style::default()
    };
    assert_eq!(
        test_canvas((1, 1), 1.0, missing).measure_label("10,20, 300x200"),
        test_canvas((1, 1), 1.0, sans).measure_label("10,20, 300x200")
    );
}
