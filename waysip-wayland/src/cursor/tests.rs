use super::*;
use wayland_client::Proxy;

/// The cursor theme was loaded from disk on every start, though it is only used when the
/// compositor lacks cursor-shape.
#[test]
fn the_theme_is_only_loaded_without_cursor_shape() {
    let (client, _server) = std::os::unix::net::UnixStream::pair().unwrap();
    let conn = Connection::from_socket(client).unwrap();
    let manager = WpCursorShapeManagerV1::inert(conn.backend().downgrade());
    let cursor = choose(Some(manager), || panic!("the theme was loaded")).unwrap();
    assert!(matches!(cursor, Cursor::Shape(_)));
    assert!(matches!(choose(None, || None), Err(WaylandError::Cursor)));
}
