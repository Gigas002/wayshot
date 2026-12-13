//! Live compositor integration tests for `waycapture-wayland`, running against private headless
//! sway instances (`waycapture_wayland::testing`). Never touches `WAYLAND_DISPLAY`.

use waycapture_core::{Frame, image::DynamicImage};
use waycapture_wayland::region::{LogicalRegion, Position, Region, Size};
use waycapture_wayland::testing::{ONE, ROTATED_HIDPI, TWO};
use waycapture_wayland::{Error, FrameMemory, Shot, WayshotTarget, sway_or_skip};

/// What a test checks of a capture: the image `waycapture-core` makes of it.
trait IntoImage {
    fn image(self) -> DynamicImage;
}

impl IntoImage for Shot {
    fn image(self) -> DynamicImage {
        waycapture_core::compose::compose(self.frames, self.region, self.max_scale)
            .expect("compose the shot")
    }
}

impl IntoImage for Frame<FrameMemory> {
    fn image(self) -> DynamicImage {
        self.into_image().expect("read the frame")
    }
}

#[test]
fn connects_and_lists_outputs_with_populated_fields() {
    let sway = sway_or_skip!(ONE);
    let conn = sway.wayshot();
    let outputs = conn.get_all_outputs();
    assert_eq!(outputs.len(), 1);
    let output = &outputs[0];
    assert_eq!(output.info.name, "HEADLESS-1");
    assert_eq!(
        output.info.physical_size,
        Size {
            width: 1280,
            height: 720
        }
    );
    assert_eq!(
        output.info.logical_region.inner.size,
        Size {
            width: 1280,
            height: 720
        }
    );
}

#[test]
fn refresh_outputs_and_toplevels_and_try_clone_succeed() {
    let sway = sway_or_skip!(ONE);
    let mut conn = sway.wayshot();
    let name_before = conn.get_all_outputs()[0].info.name.clone();
    conn.refresh_outputs().expect("refresh outputs");
    assert!(
        conn.get_all_outputs()
            .iter()
            .any(|o| o.info.name == name_before)
    );

    let _ = conn.get_all_toplevels();
    conn.refresh_toplevels().expect("refresh toplevels");
    let _ = conn.toplevel_capture_support();

    let cloned = conn.try_clone().expect("try_clone");
    assert_eq!(cloned.get_all_outputs().len(), 1);
}

#[test]
fn screenshot_all_single_output_and_region_produce_expected_sizes() {
    let sway = sway_or_skip!(ONE);
    let conn = sway.wayshot();

    let all = conn.screenshot_all(false).expect("screenshot_all").image();
    assert_eq!((all.width(), all.height()), (1280, 720));

    let output = conn.get_all_outputs()[0].clone();
    let single = conn
        .screenshot_single_output(&output, false)
        .expect("screenshot_single_output")
        .image();
    assert_eq!((single.width(), single.height()), (1280, 720));

    let region = LogicalRegion {
        inner: Region {
            position: Position { x: 100, y: 100 },
            size: Size {
                width: 400,
                height: 300,
            },
        },
    };
    let sub = conn
        .screenshot(region, false)
        .expect("screenshot region")
        .image();
    assert_eq!((sub.width(), sub.height()), (400, 300));

    assert!(matches!(
        conn.screenshot_outputs(&[], false),
        Err(Error::NoOutputs)
    ));
}

#[test]
fn available_formats_and_frame_captures_succeed() {
    let sway = sway_or_skip!(ONE);
    let conn = sway.wayshot();
    let outputs = conn.get_all_outputs().to_vec();
    let target = WayshotTarget::Screen(outputs[0].wl_output.clone());
    let formats = conn
        .get_available_frame_formats(&target)
        .expect("available formats");
    assert!(!formats.is_empty());

    let requests: Vec<_> = outputs.iter().map(|o| (o.clone(), None)).collect();
    let copies = conn
        .capture_frames(&requests, false)
        .expect("capture_frames");
    assert_eq!(copies.len(), 1);
}

#[test]
fn rotated_hidpi_output_captures_at_full_rotated_resolution() {
    let sway = sway_or_skip!(ROTATED_HIDPI);
    let conn = sway.wayshot();
    let all = conn
        .screenshot_all(false)
        .expect("rotated hidpi capture")
        .image();
    assert_eq!((all.width(), all.height()), (1080, 1920));
    let single = conn
        .screenshot_single_output(&conn.get_all_outputs()[0], false)
        .expect("single output")
        .image();
    assert_eq!((single.width(), single.height()), (1080, 1920));
}

#[test]
fn region_on_scale_1_output_beside_scale_2_stays_at_scale_1() {
    let sway = sway_or_skip!(TWO);
    let conn = sway.wayshot();
    let region = LogicalRegion {
        inner: Region {
            position: Position { x: 100, y: 100 },
            size: Size {
                width: 400,
                height: 300,
            },
        },
    };
    let shot = conn
        .screenshot(region, false)
        .expect("scale-1 region capture")
        .image();
    assert_eq!((shot.width(), shot.height()), (400, 300));
}

#[cfg(feature = "dmabuf")]
#[test]
fn dmabuf_capture_errors_without_dmabuf_connection() {
    let sway = sway_or_skip!(ONE);
    let conn = sway.wayshot();
    let target = WayshotTarget::Screen(conn.get_all_outputs()[0].wl_output.clone());
    assert!(matches!(
        conn.capture_target_frame_dmabuf(&target, false, None),
        Err(Error::NoDMAStateError)
    ));
}

/// Regression test: `capture_output_frame_shm_fd_with_format` leaked its capture frame on
/// `Error::NoSupportedBufferFormat` (the freeze's half of this test is wayfreeze-wayland's
/// now). Run a child under `WAYLAND_DEBUG=1` and assert every created object is destroyed.
#[test]
fn captures_and_unsupported_formats_destroy_all_protocol_objects() {
    use std::process::Command;

    let sway = sway_or_skip!(ONE);
    let exe = std::env::current_exe().expect("test executable path");
    let mut cmd = Command::new(exe);
    cmd.args([
        "--exact",
        "protocol_balance_child",
        "--ignored",
        "--nocapture",
    ])
    .env("WAYLAND_DEBUG", "1")
    .env("XDG_RUNTIME_DIR", sway.runtime_dir())
    .env("WAYLAND_DISPLAY", &sway.display);
    let out = cmd.output().expect("spawn protocol balance child");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "child failed ({:?}):\n{stderr}",
        out.status
    );

    for iface in [
        "ext_image_copy_capture_frame_v1",
        "ext_image_copy_capture_session_v1",
        "wl_buffer",
    ] {
        let created_pat = format!("new id {iface}#");
        let destroyed_pat = format!(" -> {iface}#");
        let created = stderr.lines().filter(|l| l.contains(&created_pat)).count();
        let destroyed = stderr
            .lines()
            .filter(|l| l.contains(&destroyed_pat) && l.contains(".destroy()"))
            .count();
        assert!(
            created > 0,
            "expected at least one {iface} created in WAYLAND_DEBUG log"
        );
        assert_eq!(
            created, destroyed,
            "protocol leak on {iface}: created {created}, destroyed {destroyed}"
        );
    }
}

#[test]
#[ignore = "helper invoked by captures_and_unsupported_formats_destroy_all_protocol_objects"]
fn protocol_balance_child() {
    use wayland_client::protocol::wl_shm;

    let conn = waycapture_wayland::WayshotConnection::new().expect("connect to private sway");
    let outputs = conn.get_all_outputs().to_vec();
    let shot = conn.screenshot_all(false).expect("screenshot_all").image();
    assert_eq!((shot.width(), shot.height()), (1280, 720));

    let tmp = tempfile::tempfile().expect("temp shm file");
    let err = conn.capture_output_frame_shm_fd_with_format(
        &outputs[0].wl_output,
        0,
        &tmp,
        wl_shm::Format::C8,
        None,
    );
    assert!(matches!(err, Err(Error::NoSupportedBufferFormat)));

    // Flush the outgoing destroy requests before exiting.
    let _ = conn.conn.flush();
}

#[test]
fn an_output_plugged_in_shows_up_on_refresh_and_captures() {
    let sway = sway_or_skip!(ONE);
    let mut conn = sway.wayshot();
    assert_eq!(conn.get_all_outputs().len(), 1);

    sway.swaymsg(&["create_output"]);
    sway.swaymsg(&["output HEADLESS-2 resolution 640x480 position 1280 0 scale 1"]);
    conn.refresh_outputs().expect("refresh outputs");

    let outputs = conn.get_all_outputs();
    assert_eq!(outputs.len(), 2, "{outputs:?}");
    let plugged = outputs
        .iter()
        .find(|o| o.info.name == "HEADLESS-2")
        .expect("the new output")
        .clone();
    assert_eq!(
        plugged.info.physical_size,
        Size {
            width: 640,
            height: 480
        }
    );
    assert_eq!(plugged.info.logical_position(), Position { x: 1280, y: 0 });
    let image = conn
        .screenshot_single_output(&plugged, false)
        .expect("capture the new output")
        .image();
    assert_eq!((image.width(), image.height()), (640, 480));
}

#[test]
fn an_output_unplugged_is_gone_on_refresh() {
    let sway = sway_or_skip!(TWO);
    let mut conn = sway.wayshot();
    assert_eq!(conn.get_all_outputs().len(), 2);

    sway.swaymsg(&["output HEADLESS-2 unplug"]);
    conn.refresh_outputs().expect("refresh outputs");

    let outputs = conn.get_all_outputs();
    assert_eq!(outputs.len(), 1, "{outputs:?}");
    assert_eq!(outputs[0].info.name, "HEADLESS-1");
    let all = conn.screenshot_all(false).expect("screenshot_all").image();
    assert_eq!((all.width(), all.height()), (1280, 720));
}

#[test]
fn an_open_window_is_listed_with_its_app_id_and_title() {
    let sway = sway_or_skip!(ONE);
    let _window = sway.window("waycapture.test", "A test window");
    let mut conn = sway.wayshot();
    conn.refresh_toplevels().expect("refresh toplevels");
    let toplevels = conn.get_all_toplevels();
    let window = toplevels
        .iter()
        .find(|t| t.app_id == "waycapture.test")
        .unwrap_or_else(|| panic!("the window in {toplevels:?}"));
    assert_eq!(window.title, "A test window");
    assert!(window.active);
}

/// Regression test: each refresh started from an empty list and kept only the toplevels
/// announced during that roundtrip, so a second refresh lost every window opened before.
#[test]
fn a_window_stays_listed_across_refreshes() {
    let sway = sway_or_skip!(ONE);
    let _window = sway.window("waycapture.test", "Stays");
    let mut conn = sway.wayshot();
    for refresh in 0..3 {
        conn.refresh_toplevels().expect("refresh toplevels");
        assert!(
            conn.get_all_toplevels()
                .iter()
                .any(|t| t.app_id == "waycapture.test"),
            "lost after refresh {refresh}: {:?}",
            conn.get_all_toplevels()
        );
    }
}

#[test]
fn windows_opened_or_closed_later_are_seen_on_refresh() {
    let sway = sway_or_skip!(ONE);
    let mut conn = sway.wayshot();
    let window = sway.window("waycapture.later", "Later");
    conn.refresh_toplevels().expect("refresh toplevels");
    assert!(
        conn.get_all_toplevels()
            .iter()
            .any(|t| t.app_id == "waycapture.later"),
        "opened: {:?}",
        conn.get_all_toplevels()
    );

    drop(window);
    conn.refresh_toplevels().expect("refresh toplevels");
    assert!(
        !conn
            .get_all_toplevels()
            .iter()
            .any(|t| t.app_id == "waycapture.later"),
        "closed: {:?}",
        conn.get_all_toplevels()
    );
}

#[test]
fn a_window_captures_at_its_size() {
    let sway = sway_or_skip!(ONE);
    let window = sway.window("waycapture.test", "Captured");
    let conn = sway.wayshot();
    if !conn.toplevel_capture_support() {
        panic!("sway offers no toplevel capture; log:\n{}", sway.log());
    }
    let toplevel = conn
        .get_all_toplevels()
        .iter()
        .find(|t| t.app_id == "waycapture.test")
        .expect("the window")
        .clone();
    let image = conn
        .screenshot_toplevel(&toplevel, false)
        .expect("capture the window")
        .image();
    assert_eq!((image.width(), image.height()), window.size());
    let pixel = image
        .to_rgb8()
        .get_pixel(image.width() / 2, image.height() / 2)
        .0;
    assert_eq!(pixel, [0x80, 0x80, 0x80]);
}

#[cfg(feature = "dmabuf")]
#[test]
fn dmabuf_capture_on_a_gpu_sway_has_the_output_size() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    let node = waycapture_wayland::testing::render_node().expect("a render node");
    let conn =
        waycapture_wayland::WayshotConnection::from_connection_with_dmabuf(sway.connect(), &node)
            .expect("dmabuf connection");
    let output = conn.get_all_outputs()[0].clone();
    let target = WayshotTarget::Screen(output.wl_output);
    let (format, _guard, bo) = conn
        .capture_target_frame_dmabuf(&target, false, None)
        .expect("dmabuf capture");
    assert_eq!(
        format.size,
        Size {
            width: 1280,
            height: 720
        }
    );
    assert_eq!((bo.width(), bo.height()), (1280, 720));
}

#[cfg(feature = "dmabuf")]
#[test]
fn a_dmabuf_connection_without_linux_dmabuf_names_the_protocol() {
    // A pixman sway offers no zwp_linux_dmabuf_v1.
    let sway = sway_or_skip!(ONE);
    let Some(node) = waycapture_wayland::testing::render_node() else {
        return;
    };
    let err =
        waycapture_wayland::WayshotConnection::from_connection_with_dmabuf(sway.connect(), &node)
            .expect_err("no linux-dmabuf on a pixman sway");
    assert!(
        matches!(&err, Error::ProtocolNotFound(name) if name.contains("zwp_linux_dmabuf_v1")),
        "{err:?}"
    );
}

#[test]
fn an_output_captured_into_an_shm_buffer_carries_the_output_transform() {
    let sway = sway_or_skip!(ROTATED_HIDPI);
    let conn = sway.wayshot();
    let output = conn.get_all_outputs()[0].clone();
    let buffer = conn
        .capture_output_buffer_shm(&output, false)
        .expect("shm buffer capture");
    assert!(!buffer.is_dmabuf());
    assert_eq!(buffer.transform(), output.info.transform);
    assert_ne!(buffer.transform(), waycapture_core::Transform::Normal);
}

#[cfg(feature = "dmabuf")]
#[test]
fn the_compositor_names_its_gpu_and_outputs_are_captured_into_dmabufs() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    let mut conn = sway.wayshot();
    assert!(
        conn.use_compositor_dmabuf().expect("ask for the device"),
        "a GPU sway names its device"
    );
    let output = conn.get_all_outputs()[0].clone();
    let buffer = conn
        .capture_output_buffer_dmabuf(&output, false)
        .expect("dmabuf buffer capture");
    assert!(buffer.is_dmabuf());
    assert_eq!(buffer.transform(), waycapture_core::Transform::Normal);
}

#[cfg(feature = "dmabuf")]
#[test]
fn a_software_compositor_without_a_device_keeps_captures_in_shm() {
    let sway = sway_or_skip!(ONE);
    let mut conn = sway.wayshot();
    if conn.use_compositor_dmabuf().expect("ask for the device") {
        // This sway renders on a GPU after all: nothing to check.
        return;
    }
    let output = conn.get_all_outputs()[0].clone();
    assert!(matches!(
        conn.capture_output_buffer_dmabuf(&output, false),
        Err(Error::NoDMAStateError)
    ));
}

#[cfg(feature = "dmabuf")]
#[test]
fn a_dmabuf_buffer_is_allocated_on_the_compositor_s_gpu() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    let mut conn = sway.wayshot();
    assert!(conn.use_compositor_dmabuf().expect("ask for the device"));
    // A format and modifiers the compositor offers (NVIDIA has no linear layout).
    let output = conn.get_all_outputs()[0].wl_output.clone();
    let (state, frame) = conn
        .capture_target_frame_get_state(&WayshotTarget::Screen(output), false, None)
        .expect("buffer constraints");
    frame.destroy();
    let offered = state
        .dmabuf_formats
        .first()
        .expect("a dmabuf format")
        .clone();
    let buffer = conn
        .allocate_dmabuf_buffer(offered.format, (64, 32), &offered.modifiers)
        .expect("allocate");
    assert_eq!(buffer.size(), (64, 32));
    assert_eq!(buffer.fourcc(), offered.format);
    assert!(!buffer.fds().is_empty());
    assert_eq!(buffer.fds().len(), buffer.planes().len());
    assert!(buffer.planes()[0].1 >= 64 * 4, "a row holds the pixels");
    // The compositor took the wl_buffer without a protocol error.
    conn.conn.roundtrip().expect("roundtrip");
    drop(buffer);
    conn.conn
        .roundtrip()
        .expect("roundtrip after destroying it");
}

#[cfg(feature = "dmabuf")]
#[test]
fn allocating_a_dmabuf_without_a_device_is_an_error() {
    let sway = sway_or_skip!(ONE);
    let conn = sway.wayshot();
    assert!(matches!(
        conn.allocate_dmabuf_buffer(u32::from_le_bytes(*b"XR24"), (64, 32), &[]),
        Err(Error::NoDMAStateError)
    ));
}

#[test]
fn outputs_are_listed_in_place_without_capture_protocols() {
    let sway = sway_or_skip!(TWO);
    let outputs = waycapture_wayland::list_outputs(&sway.connect()).unwrap();
    // In the compositor's order, which a headless sway doesn't fix: compared by name.
    let mut placed: Vec<_> = outputs
        .iter()
        .map(|o| {
            (
                o.info.name.as_str(),
                o.info.logical_region.inner.position,
                o.info.logical_region.inner.size,
            )
        })
        .collect();
    placed.sort_by_key(|(name, ..)| *name);
    assert_eq!(
        placed,
        [
            (
                "HEADLESS-1",
                waycapture_core::Position { x: 0, y: 0 },
                Size {
                    width: 1280,
                    height: 720
                }
            ),
            (
                "HEADLESS-2",
                waycapture_core::Position { x: 1280, y: 0 },
                Size {
                    width: 640,
                    height: 360
                }
            ),
        ]
    );
}

#[test]
fn a_region_on_no_output_is_named() {
    let sway = sway_or_skip!(ONE);
    let region = LogicalRegion {
        inner: Region {
            position: Position { x: 5000, y: 5000 },
            size: Size {
                width: 10,
                height: 10,
            },
        },
    };
    // It was `Error::NoOutputs`, "no outputs supplied".
    let err = sway.wayshot().screenshot(region, false).unwrap_err();
    assert!(
        matches!(err, Error::RegionOnNoOutput(r) if r == region),
        "{err}"
    );
    assert_eq!(
        Error::RegionOnNoOutput(region).to_string(),
        "the region (5000, 5000) (10x10) is on no output"
    );
}

#[test]
fn a_region_off_the_desktop_is_clipped_to_the_outputs_bounding_box() {
    let sway = sway_or_skip!(TWO);
    // TWO: 1280x720 at (0, 0) and 640x360 logical at (1280, 0): a 1920x720 desktop.
    let region = LogicalRegion {
        inner: Region {
            position: Position { x: 1200, y: 300 },
            size: Size {
                width: 2000,
                height: 1000,
            },
        },
    };
    let shot = sway.wayshot().screenshot(region, false).expect("capture");
    // It was the region as asked, 2000x1000, transparent beyond the desktop.
    let clipped = LogicalRegion {
        inner: Region {
            position: Position { x: 1200, y: 300 },
            size: Size {
                width: 720,
                height: 420,
            },
        },
    };
    assert_eq!(shot.region, clipped);
    let image = shot.image().into_rgba8();
    // Both outputs are in it (scale 2: twice the logical size)...
    assert_eq!((image.width(), image.height()), (1440, 840));
    assert_eq!(image.get_pixel(10, 10)[3], 255, "the scale-1 output");
    assert_eq!(image.get_pixel(1000, 10)[3], 255, "the scale-2 output");
    // ...and the gap below the scale-2 output stays transparent, as before.
    assert_eq!(image.get_pixel(1000, 500)[3], 0, "the gap between outputs");
}

#[cfg(feature = "dmabuf")]
#[test]
fn the_compositor_s_render_node_is_known_once_its_dmabufs_are_used() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    let mut conn =
        waycapture_wayland::WayshotConnection::from_connection(sway.connect()).expect("connect");
    assert_eq!(conn.dmabuf_render_node(), None);
    assert!(
        conn.use_compositor_dmabuf().expect("ask"),
        "a GPU sway names its GPU"
    );
    let gpu = waycapture_wayland::testing::render_node().expect("the sway's GPU");
    assert_eq!(conn.dmabuf_render_node(), Some(gpu.as_path()));
}
