//! The capture session on a private headless sway (`waycapture_wayland::testing`).

use waycapture_wayland::sway_or_skip;
use waycapture_wayland::testing::ONE;
use waycast_core::Size;
use waycast_wayland::Session;

#[test]
fn a_session_announces_the_output_s_size_and_shm_formats() {
    let sway = sway_or_skip!(ONE);
    let capture = sway.wayshot();
    let output = capture.get_all_outputs()[0].clone();
    let session = Session::new(&capture, &output, false).expect("session");
    let constraints = session.constraints();
    assert_eq!(constraints.size, Size::from((1280, 720)));
    assert!(!constraints.shm_formats.is_empty(), "{constraints:?}");
}
