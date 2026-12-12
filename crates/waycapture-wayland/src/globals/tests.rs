use super::*;

#[test]
fn what_the_compositor_lacks_is_named_in_order() {
    let announced = ["wl_compositor", "wl_shm", "wl_seat"];
    assert_eq!(
        missing_from(
            announced.iter().copied(),
            &["zxdg_output_manager_v1", "wl_seat", "zwlr_layer_shell_v1"]
        ),
        ["zxdg_output_manager_v1", "zwlr_layer_shell_v1"]
    );
    assert!(missing_from(announced.iter().copied(), &["wl_shm"]).is_empty());
}

#[test]
fn a_given_connection_is_used_as_it_is() {
    let (client, _server) = std::os::unix::net::UnixStream::pair().unwrap();
    let conn = Connection::from_socket(client).unwrap();
    let id = conn.backend().display_id();
    assert_eq!(connect(Some(conn)).unwrap().backend().display_id(), id);
}
