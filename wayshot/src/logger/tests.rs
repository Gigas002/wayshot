use tracing::Level;

use crate::settings::Settings;

// `tracing_subscriber::fmt().init()` installs a global default subscriber and panics
// if called twice. Keep this as the only unit test calling `logger::init`.
#[test]
fn init_installs_a_global_subscriber_without_panicking() {
    let settings = Settings {
        log_level: Level::DEBUG,
        ..Settings::default()
    };
    super::init(&settings);
    tracing::debug!("logger smoke test");
}
