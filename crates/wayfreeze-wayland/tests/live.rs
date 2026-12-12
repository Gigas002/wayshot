//! Live tests of `wayfreeze-wayland` against a private headless sway
//! (`waycapture_wayland::testing`). Never touches the desktop session.

use waycapture_wayland::shm::{Image, PixelFormat};
use waycapture_wayland::testing::{ONE, Sway, TWO};
use waycapture_wayland::{CapturedBuffer, Output, sway_or_skip};
use wayfreeze_wayland::{freeze, freeze_images};

/// The color at the middle of `output`, as a fresh capture sees it.
fn middle(sway: &Sway, output: usize) -> Vec<u8> {
    let conn = sway.wayshot();
    let output = &conn.get_all_outputs()[output];
    let pixels = conn
        .screenshot_single_output(output, false)
        .expect("capture")
        .into_pixels()
        .expect("read the capture");
    let bpp = pixels.data.len() / (pixels.size.width * pixels.size.height) as usize;
    let at = ((pixels.size.height / 2 * pixels.size.width + pixels.size.width / 2) as usize) * bpp;
    pixels.data[at..at + 3].to_vec()
}

fn buffers(conn: &waycapture_wayland::WayshotConnection) -> Vec<(Output, CapturedBuffer)> {
    conn.get_all_outputs()
        .iter()
        .map(|output| {
            let buffer = conn
                .capture_output_buffer_shm(output, false)
                .expect("capture into a buffer");
            (output.clone(), buffer)
        })
        .collect()
}

#[test]
fn a_frozen_output_keeps_showing_its_capture_until_unfrozen() {
    let sway = sway_or_skip!(ONE);
    let before = middle(&sway, 0);
    assert_ne!(
        before,
        [0x80, 0x80, 0x80],
        "the background isn't the window's gray"
    );

    let conn = sway.wayshot();
    let frozen = freeze(&conn, &buffers(&conn)).expect("freeze");
    // The harness window is 0x808080 gray and tiled over the whole output.
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!(
        middle(&sway, 0),
        before,
        "the window is hidden while frozen"
    );

    frozen.unfreeze().expect("unfreeze");
    assert_eq!(
        middle(&sway, 0),
        [0x80, 0x80, 0x80],
        "the window shows once unfrozen"
    );
}

#[test]
fn every_output_is_frozen_and_dropping_unfreezes() {
    let sway = sway_or_skip!(TWO);
    let before = [middle(&sway, 0), middle(&sway, 1)];
    let conn = sway.wayshot();
    let frozen = freeze(&conn, &buffers(&conn)).expect("freeze");
    // Opens on the focused output, whichever it is.
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!([middle(&sway, 0), middle(&sway, 1)], before);
    drop(frozen);
    let after = [middle(&sway, 0), middle(&sway, 1)];
    assert!(
        after.contains(&vec![0x80, 0x80, 0x80]),
        "the window shows once the freeze is dropped: {after:?}"
    );
}

#[test]
fn dmabuf_captures_freeze_a_gpu_sway() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    let before = middle(&sway, 0);
    let mut conn = sway.wayshot();
    assert!(conn.use_compositor_dmabuf().expect("ask for the device"));
    let buffers: Vec<_> = conn
        .get_all_outputs()
        .iter()
        .map(|output| {
            let buffer = conn
                .capture_output_buffer_dmabuf(output, false)
                .expect("capture into a dmabuf");
            assert!(buffer.is_dmabuf());
            (output.clone(), buffer)
        })
        .collect();
    let frozen = freeze(&conn, &buffers).expect("freeze");
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!(
        middle(&sway, 0),
        before,
        "the window is hidden while frozen"
    );
    frozen.unfreeze().expect("unfreeze");
    assert_eq!(middle(&sway, 0), [0x80, 0x80, 0x80]);
}

/// Regression test (ported from waycapture-wayland's freeze): freezing used to leak
/// `wp_viewport` and `wl_surface` proxies. Run a child under `WAYLAND_DEBUG=1` that freezes
/// and unfreezes, and assert every object it created is destroyed.
#[test]
fn freezing_destroys_every_protocol_object_it_creates() {
    use std::process::Command;

    let sway = sway_or_skip!(ONE);
    let out = Command::new(std::env::current_exe().expect("test executable path"))
        .args(["--exact", "freeze_child", "--ignored", "--nocapture"])
        .env("WAYLAND_DEBUG", "1")
        .env("XDG_RUNTIME_DIR", sway.runtime_dir())
        .env("WAYLAND_DISPLAY", &sway.display)
        .output()
        .expect("spawn the freezing child");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "child failed ({:?}):\n{stderr}",
        out.status
    );

    for iface in [
        "wl_surface",
        "zwlr_layer_surface_v1",
        "wp_viewport",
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
            "expected at least one {iface} created in the WAYLAND_DEBUG log"
        );
        assert_eq!(
            created, destroyed,
            "protocol leak on {iface}: created {created}, destroyed {destroyed}"
        );
    }
}

#[test]
#[ignore = "helper invoked by freezing_destroys_every_protocol_object_it_creates"]
fn freeze_child() {
    let conn = waycapture_wayland::WayshotConnection::new().expect("connect to the private sway");
    let buffers = buffers(&conn);
    freeze(&conn, &buffers)
        .expect("freeze")
        .unfreeze()
        .expect("unfreeze");
    drop(buffers);
    // Flush the outgoing destroy requests before exiting.
    let _ = conn.conn.flush();
}

#[test]
fn an_uploaded_image_shows_until_unfrozen() {
    let sway = sway_or_skip!(TWO);
    let before = [middle(&sway, 0), middle(&sway, 1)];
    let conn = sway.wayshot();
    // Red, in Xrgb8888's bytes (B, G, R, X), at each output's size in pixels.
    let images: Vec<_> = conn
        .get_all_outputs()
        .iter()
        .map(|output| {
            let size = output.info.physical_size;
            let data = [0, 0, 0xff, 0xff].repeat((size.width * size.height) as usize);
            (output.clone(), size, data)
        })
        .collect();
    let shown: Vec<_> = images
        .iter()
        .map(|(output, size, data)| {
            (
                output.clone(),
                Image {
                    format: PixelFormat::Xrgb8888,
                    width: size.width,
                    height: size.height,
                    stride: size.width as usize * 4,
                    data,
                },
            )
        })
        .collect();
    let frozen = freeze_images(&conn.conn, &conn.globals, &shown).expect("freeze");
    assert_eq!(
        [middle(&sway, 0), middle(&sway, 1)],
        [[0xff, 0, 0], [0xff, 0, 0]]
    );
    frozen.unfreeze().expect("unfreeze");
    assert_eq!([middle(&sway, 0), middle(&sway, 1)], before);
}

#[test]
fn an_image_short_of_its_size_is_refused() {
    let sway = sway_or_skip!(ONE);
    let conn = sway.wayshot();
    let output = conn.get_all_outputs()[0].clone();
    let image = Image {
        format: PixelFormat::Xrgb8888,
        width: 10,
        height: 10,
        stride: 40,
        data: &[0; 399],
    };
    let err = freeze_images(&conn.conn, &conn.globals, &[(output, image)]).unwrap_err();
    assert!(
        matches!(&err, wayfreeze_wayland::Error::Image(name) if name == "HEADLESS-1"),
        "{err}"
    );
}
