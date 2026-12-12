use std::os::unix::net::UnixStream;

use smithay_client_toolkit::foreign_toplevel_list::ForeignToplevelInfo;
use wayland_backend::client::Backend;
use wayland_client::{Connection, Proxy};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;

fn inert_handle() -> ExtForeignToplevelHandleV1 {
    let (client, server) = UnixStream::pair().expect("unix stream");
    Box::leak(Box::new(server));
    let conn = Connection::from_backend(Backend::connect(client).expect("backend"));
    Proxy::inert(conn.backend().downgrade())
}

#[test]
fn toplevel_takes_what_the_compositor_sent() {
    let handle = inert_handle();
    let mut info = ForeignToplevelInfo::default();
    info.title = "My App".to_string();
    info.app_id = "com.example.app".to_string();
    info.identifier = "id-1".to_string();
    let toplevel = super::toplevel(handle.clone(), &info);
    assert_eq!(toplevel.handle, handle);
    assert_eq!(toplevel.title, "My App");
    assert_eq!(toplevel.app_id, "com.example.app");
    assert_eq!(toplevel.identifier, "id-1");
    assert!(toplevel.active);
}

#[test]
fn toplevel_without_a_title_keeps_it_empty() {
    let toplevel = super::toplevel(inert_handle(), &ForeignToplevelInfo::default());
    assert!(toplevel.title.is_empty());
    assert!(toplevel.app_id.is_empty());
    assert!(toplevel.active);
}

#[test]
fn an_output_without_a_name_is_skipped() {
    let unnamed = waycapture_core::OutputInfo::default();
    assert_eq!(super::named(unnamed), None);
    let named = waycapture_core::OutputInfo {
        name: "DP-1".into(),
        ..Default::default()
    };
    assert_eq!(super::named(named.clone()), Some(named));
}
