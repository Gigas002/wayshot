use std::mem;
use std::os::unix::net::UnixStream;

use waycapture_core::{OutputInfo, Position, Size, Transform};
use wayland_backend::client::Backend;
use wayland_client::Proxy;
use wayland_client::protocol::wl_output::{self, WlOutput};

use super::{Output, SingleOutputInfo, ToOutput, core_transform_to_wl, info_from_parts};

fn dummy_wl_output() -> WlOutput {
    let (client, server) = UnixStream::pair().expect("unix stream");
    Box::leak(Box::new(server));
    let backend = Backend::connect(client).expect("backend");
    let weak = backend.downgrade();
    Box::leak(Box::new(backend));
    WlOutput::inert(weak)
}

fn output() -> Output {
    Output {
        wl_output: dummy_wl_output(),
        info: OutputInfo {
            name: "HDMI-1".into(),
            description: "Display".into(),
            scale: 1,
            physical_size: (1920, 1080).into(),
            ..OutputInfo::default()
        },
    }
}

#[test]
fn an_output_shows_as_its_description() {
    let output = output();
    assert_eq!(output.to_string(), "HDMI-1 (Display)");
    assert!(std::ptr::eq(output.as_ref(), &output.wl_output));
    mem::forget(output);
}

#[test]
fn wayshot_target_from_output() {
    let target = crate::WayshotTarget::from(output());
    match &target {
        crate::WayshotTarget::Screen(wl_output) => {
            let _ = wl_output.version();
        }
        crate::WayshotTarget::Toplevel(_) => panic!("Expected Screen variant"),
    }
    mem::forget(target);
}

#[test]
fn a_bare_wl_output_is_an_output_with_defaults() {
    for converted in [dummy_wl_output().output(), (&dummy_wl_output()).output()] {
        assert_eq!(
            converted.info,
            OutputInfo {
                scale: 1,
                ..OutputInfo::default()
            }
        );
        mem::forget(converted);
    }
}

#[test]
fn a_single_output_keeps_its_transform() {
    let single = SingleOutputInfo::new(dummy_wl_output()).transform(wl_output::Transform::_270);
    let converted = (&single).output();
    assert_eq!(converted.info.transform, Transform::Rotate270);
    mem::forget(converted);
    mem::forget(single);
}

#[test]
fn an_output_converts_to_itself() {
    let original = output();
    let by_ref = (&original).output();
    assert_eq!(by_ref, original);
    let owned = original.output();
    assert_eq!(owned.info.name, "HDMI-1");
    mem::forget(by_ref);
    mem::forget(owned);
}

#[test]
fn transforms_convert_both_ways() {
    for transform in [
        wl_output::Transform::Normal,
        wl_output::Transform::_90,
        wl_output::Transform::_180,
        wl_output::Transform::_270,
        wl_output::Transform::Flipped,
        wl_output::Transform::Flipped90,
        wl_output::Transform::Flipped180,
        wl_output::Transform::Flipped270,
    ] {
        assert_eq!(
            core_transform_to_wl(super::wl_transform_to_core(transform)),
            transform
        );
    }
}

// --- info_from_parts: what the compositor sent, as an OutputInfo ---

#[test]
fn info_from_parts_maps_every_field() {
    let info = info_from_parts(
        Some("DP-1".to_string()),
        Some("Monitor".to_string()),
        wl_output::Transform::_90,
        2,
        Some((2560, 1440)),
        Some((-1440, 200)),
        Some((720, 1280)),
    )
    .expect("a named output");
    assert_eq!(info.name, "DP-1");
    assert_eq!(info.description, "Monitor");
    assert_eq!(info.transform, Transform::Rotate90);
    assert_eq!(info.scale, 2);
    assert_eq!(info.physical_size, (2560, 1440).into());
    assert_eq!(info.logical_position(), Position { x: -1440, y: 200 });
    assert_eq!(info.logical_size(), (720, 1280).into());
}

#[test]
fn info_from_parts_without_a_name_is_none() {
    // A wl_output below version 4 has no name: it is skipped, as before.
    let info = info_from_parts(
        None,
        Some("Monitor".to_string()),
        wl_output::Transform::Normal,
        1,
        Some((1920, 1080)),
        Some((0, 0)),
        Some((1920, 1080)),
    );
    assert!(info.is_none());
}

#[test]
fn info_from_parts_defaults_what_was_not_sent() {
    let info = info_from_parts(
        Some("HDMI-A-1".to_string()),
        None,
        wl_output::Transform::Normal,
        0,
        None,
        None,
        Some((-5, 10)),
    )
    .expect("a named output");
    assert_eq!(info.description, "");
    assert_eq!(info.scale, 1, "a scale below 1 is 1");
    assert_eq!(info.physical_size, Size::default());
    assert_eq!(info.logical_position(), Position::default());
    // A negative size from a confused compositor clamps to 0 instead of wrapping.
    assert_eq!(
        info.logical_size(),
        Size {
            width: 0,
            height: 10
        }
    );
}
