use super::*;

use wayland_client::{Connection, Proxy};

/// A wl_shm that is never sent to: the pool's memory is real, its requests go nowhere.
fn inert_shm() -> (Shm, QueueHandle<State>) {
    let (client, server) = std::os::unix::net::UnixStream::pair().unwrap();
    Box::leak(Box::new(server));
    let conn = Connection::from_socket(client).unwrap();
    let qh = conn.new_event_queue::<State>().handle();
    let shm = Shm::from(wl_shm::WlShm::inert(conn.backend().downgrade()));
    (shm, qh)
}

#[test]
fn a_buffer_holds_its_pixels() {
    let (shm, qh) = inert_shm();
    let (mut buffer, _wl) = Buffer::new(&shm, &qh, (10, 3)).unwrap();
    assert_eq!(layout((10, 3)).unwrap(), (40, 120));
    assert_eq!(buffer.as_mut().len(), 120);
    buffer.as_mut()[119] = 7;
}

#[test]
fn a_buffer_needs_a_size() {
    let (shm, qh) = inert_shm();
    for size in [(0, 3), (3, 0), (-1, 3), (i32::MAX, 1), (1 << 20, 1 << 20)] {
        let err = Buffer::new(&shm, &qh, size).unwrap_err();
        assert!(matches!(err, WaylandError::Buffer { .. }), "{size:?}");
    }
}
