use waycapture_core::OutputInfo;
use wayshot_core::{Backend, Target};

use super::SystemBackend;
use crate::Error;

fn outputs_only() -> SystemBackend {
    SystemBackend::OutputsOnly {
        outputs: vec![OutputInfo {
            name: "DP-1".to_string(),
            ..OutputInfo::default()
        }],
        missing: "ext_image_copy_capture_manager_v1".to_string(),
    }
}

#[test]
fn outputs_only_lists_its_outputs_and_no_windows() {
    let backend = outputs_only();
    let names: Vec<_> = backend.outputs().into_iter().map(|o| o.name).collect();
    assert_eq!(names, ["DP-1"]);
    assert!(backend.toplevels().is_empty());
}

#[test]
fn outputs_only_names_the_missing_protocol_when_asked_to_capture() {
    let err = outputs_only().capture(&Target::All, false).unwrap_err();
    assert!(
        matches!(
            &err,
            Error::Wayland(waycapture_wayland::Error::ProtocolNotFound(name))
                if name == "ext_image_copy_capture_manager_v1"
        ),
        "{err}"
    );
}
