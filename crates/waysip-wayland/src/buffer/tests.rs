use super::*;

#[test]
fn a_buffer_holds_its_pixels() {
    let (mut buffer, file, stride) = Buffer::new((10, 3)).unwrap();
    assert_eq!(stride, 40);
    assert_eq!(buffer.as_mut().len(), 120);
    assert_eq!(file.metadata().unwrap().len(), 120);
    buffer.as_mut()[119] = 7;
}

#[test]
fn a_buffer_needs_a_size() {
    for size in [(0, 3), (3, 0), (-1, 3), (i32::MAX, 1), (1 << 20, 1 << 20)] {
        let err = Buffer::new(size).unwrap_err();
        assert!(matches!(err, WaylandError::Buffer { .. }), "{size:?}");
    }
}
