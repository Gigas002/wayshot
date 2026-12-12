//! Reaching the compositor: the connection and the globals it announces.

use wayland_client::globals::GlobalList;
use wayland_client::{ConnectError, Connection};

#[cfg(test)]
mod tests;

/// `conn`, or a connection to the compositor `WAYLAND_DISPLAY` (or `WAYLAND_SOCKET`)
/// names.
///
/// # Errors
///
/// [`ConnectError`] when there is no compositor to connect to.
pub fn connect(conn: Option<Connection>) -> Result<Connection, ConnectError> {
    conn.map_or_else(Connection::connect_to_env, Ok)
}

/// The interfaces in `wanted` that the compositor doesn't announce, in `wanted`'s order.
pub fn missing<'a>(globals: &GlobalList, wanted: &[&'a str]) -> Vec<&'a str> {
    globals
        .contents()
        .with_list(|list| missing_from(list.iter().map(|g| g.interface.as_str()), wanted))
}

/// The interfaces in `wanted` that `announced` lacks.
pub(crate) fn missing_from<'a, 'b>(
    announced: impl Iterator<Item = &'b str> + Clone,
    wanted: &[&'a str],
) -> Vec<&'a str> {
    wanted
        .iter()
        .copied()
        .filter(|w| !announced.clone().any(|a| a == *w))
        .collect()
}
