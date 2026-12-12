use super::*;

/// A proxy that is never sent: for the plain-value parts.
fn inert<I: Proxy>() -> I {
    let (client, _server) = std::os::unix::net::UnixStream::pair().unwrap();
    let conn = Connection::from_socket(client).unwrap();
    I::inert(conn.backend().downgrade())
}

#[test]
fn an_output_is_known_once_its_xdg_output_is() {
    let mut output = Output::new(1, inert());
    output.name = "DP-1".to_string();
    output.description = "A monitor".to_string();
    output.mode = Size::from((2560, 1440));
    output.scale = 0;
    assert_eq!(output.info(), None);
    output.xdg = Some(Xdg {
        proxy: inert(),
        size: Size::from((1280, 720)),
        position: Position { x: 1920, y: 0 },
        name: "DP-1".to_string(),
        description: "xdg description".to_string(),
    });
    let info = output.info().unwrap();
    assert_eq!(info.screen.get_name(), "DP-1");
    assert_eq!(info.screen.get_description(), "A monitor");
    assert_eq!(info.screen.get_size(), Size::from((1280, 720)));
    assert_eq!(info.screen.get_wloutput_size(), Size::from((2560, 1440)));
    assert_eq!(info.screen.get_position(), Position { x: 1920, y: 0 });
    assert_eq!(info.scale, 1, "at least 1");
    assert_eq!(info.logical_description, "xdg description");
}
