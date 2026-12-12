use super::*;

fn sized(width: u32, height: u32) -> OutputInfo {
    let mut info = OutputInfo {
        name: "DP-1".into(),
        scale: 1,
        ..OutputInfo::default()
    };
    info.logical_region.inner.size = (width, height).into();
    info
}

#[test]
fn an_output_is_known_once_its_logical_size_is() {
    let info = sized(1280, 720);
    assert_eq!(complete(info.clone()), Some(info));
}

#[test]
fn an_output_without_a_logical_size_is_not_known_yet() {
    for (width, height) in [(0, 0), (1280, 0), (0, 720)] {
        assert_eq!(complete(sized(width, height)), None, "{width}x{height}");
    }
}
