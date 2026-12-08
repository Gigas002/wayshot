use std::io;
use std::path::PathBuf;

use super::{AppError, ConfigError, UsageError, map_io};

#[test]
fn config_error_messages_include_path() {
    let path = PathBuf::from("/tmp/wayshot.toml");
    assert!(
        ConfigError::NotFound(path.clone())
            .to_string()
            .contains("/tmp/wayshot.toml")
    );
    assert!(
        ConfigError::Read {
            path: path.clone(),
            source: io::Error::new(io::ErrorKind::PermissionDenied, "denied"),
        }
        .to_string()
        .contains("/tmp/wayshot.toml")
    );
    assert!(
        ConfigError::Parse {
            path: path.clone(),
            message: "bad toml".to_string(),
        }
        .to_string()
        .contains("bad toml")
    );
    assert!(
        ConfigError::InvalidValue {
            path,
            message: "unknown level".to_string(),
        }
        .to_string()
        .contains("unknown level")
    );
}

#[test]
fn usage_error_messages_are_clear() {
    let err = UsageError::InvalidGeometry("bad".to_string());
    assert!(err.to_string().contains("--geometry-string"));

    let err = UsageError::InvalidFileNameFormat {
        format: "shot-%K".to_string(),
        reason: "unknown directive".to_string(),
    };
    assert!(err.to_string().contains("shot-%K"));
}

#[test]
fn map_io_converts_broken_pipe() {
    let broken = map_io(io::Error::new(io::ErrorKind::BrokenPipe, "closed"));
    assert!(matches!(broken, AppError::BrokenPipe));

    let other = map_io(io::Error::new(io::ErrorKind::PermissionDenied, "denied"));
    assert!(matches!(other, AppError::Io(_)));
}
