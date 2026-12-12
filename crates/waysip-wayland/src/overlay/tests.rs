use super::*;

#[test]
fn a_fractional_scale_counts_in_120_parts() {
    assert_eq!(fractional(120), 1.0);
    assert_eq!(fractional(180), 1.5);
    assert_eq!(fractional(150), 1.25);
    assert_eq!(fractional(0), 1.0 / 120.0, "never zero");
}

#[test]
fn buffers_are_the_logical_size_times_the_scale_rounded() {
    assert_eq!(pixels((1280, 720), 1.5), Some((1920, 1080)));
    assert_eq!(pixels((1366, 768), 1.25), Some((1708, 960)));
    assert_eq!(pixels((1280, 720), 2.0), Some((2560, 1440)));
    assert_eq!(pixels((i32::MAX, 1), 2.0), None);
}
