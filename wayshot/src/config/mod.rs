//! TOML configuration file schema and loader (`config.toml`).
//!
//! Every field is `Option<T>` with `#[serde(deny_unknown_fields)]`, so unset keys are always
//! distinguishable from explicit values and typos fail fast at load time (exit code 2).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::encoding::EncodingFormat;
use crate::error::ConfigError;

#[cfg(test)]
mod tests;

/// Top-level TOML configuration file structure.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileConfig {
    pub(crate) base: Option<BaseConfig>,
    pub(crate) file: Option<FileSection>,
    pub(crate) geometry: Option<GeometryConfig>,
    pub(crate) encoding: Option<EncodingConfig>,
    pub(crate) notification: Option<NotificationConfig>,
}

impl FileConfig {
    /// Reads and validates a config file. Returns `Ok(None)` when `path` does not exist.
    pub(crate) fn load_optional(path: &Path) -> Result<Option<Self>, ConfigError> {
        let mut config_file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(ConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        let mut config_str = String::new();
        config_file
            .read_to_string(&mut config_str)
            .map_err(|source| ConfigError::Read {
                path: path.to_path_buf(),
                source,
            })?;
        let config: Self = toml::from_str(&config_str).map_err(|e| ConfigError::Parse {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
        config.validate(path)?;
        Ok(Some(config))
    }

    /// Reads and validates a config file that must exist (explicit `--config`).
    pub(crate) fn load_required(path: &Path) -> Result<Self, ConfigError> {
        Self::load_optional(path)?.ok_or_else(|| ConfigError::NotFound(path.to_path_buf()))
    }

    /// Validates string-typed and bounded config values so misspelt names are never silently
    /// ignored.
    fn validate(&self, path: &Path) -> Result<(), ConfigError> {
        let invalid = |message: String| ConfigError::InvalidValue {
            path: path.to_path_buf(),
            message,
        };
        if let Some(level) = self.base.as_ref().and_then(|b| b.log_level.as_deref())
            && !["trace", "debug", "info", "warn", "error"].contains(&level)
        {
            return Err(invalid(format!(
                "[base] log_level: unknown level '{level}' (trace, debug, info, warn, error)"
            )));
        }
        let png = self.encoding.as_ref().and_then(|e| e.png.as_ref());
        match png.and_then(|p| p.compression.as_ref()) {
            Some(PngCompression::Level(level)) if *level > 9 => {
                return Err(invalid(format!(
                    "[encoding.png] compression: level {level} is out of range (0-9)"
                )));
            }
            Some(PngCompression::Named(name))
                if !["default", "best", "fast", "none", "uncompressed"]
                    .contains(&name.as_str()) =>
            {
                return Err(invalid(format!(
                    "[encoding.png] compression: unknown value '{name}' \
                     (default, fast, best, none, uncompressed or 0-9)"
                )));
            }
            _ => {}
        }
        if let Some(filter) = png.and_then(|p| p.filter.as_deref())
            && !["none", "sub", "up", "avg", "paeth", "adaptive"].contains(&filter)
        {
            return Err(invalid(format!(
                "[encoding.png] filter: unknown value '{filter}' \
                 (none, sub, up, avg, paeth, adaptive)"
            )));
        }
        let jxl = self.encoding.as_ref().and_then(|e| e.jxl.as_ref());
        if let Some(distance) = jxl.and_then(|j| j.distance)
            && (!distance.is_finite() || !(0.0..=25.0).contains(&distance))
        {
            return Err(invalid(format!(
                "[encoding.jxl] distance: {distance} is out of range (0.0-25.0)"
            )));
        }
        if let Some(effort) = jxl.and_then(|j| j.effort)
            && !(1..=10).contains(&effort)
        {
            return Err(invalid(format!(
                "[encoding.jxl] effort: {effort} is out of range (1-10)"
            )));
        }
        Ok(())
    }
}

/// Default configuration file path (`$XDG_CONFIG_HOME/wayshot/config.toml`).
pub(crate) fn default_path() -> PathBuf {
    dirs::config_local_dir()
        .map(|path| path.join("wayshot").join("config.toml"))
        .unwrap_or_default()
}

/// `[base]` table in `config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BaseConfig {
    pub(crate) output: Option<String>,
    pub(crate) cursor: Option<bool>,
    pub(crate) freeze: Option<bool>,
    pub(crate) delay: Option<u32>,
    pub(crate) clipboard: Option<bool>,
    pub(crate) file: Option<bool>,
    pub(crate) stdout: Option<bool>,
    pub(crate) log_level: Option<String>,
    pub(crate) notifications: Option<bool>,
    pub(crate) geometry_foreground_color: Option<String>,
    pub(crate) geometry_background_color: Option<String>,
}

/// `[file]` table in `config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FileSection {
    pub(crate) path: Option<PathBuf>,
    pub(crate) name_format: Option<String>,
    pub(crate) encoding: Option<EncodingFormat>,
}

/// `[geometry]` table in `config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GeometryConfig {
    pub(crate) foreground_color: Option<String>,
    pub(crate) background_color: Option<String>,
}

/// `[encoding]` table in `config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EncodingConfig {
    pub(crate) jxl: Option<JxlConfig>,
    pub(crate) png: Option<PngConfig>,
}

/// `[encoding.jxl]` table in `config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JxlConfig {
    pub(crate) lossless: Option<bool>,
    pub(crate) distance: Option<f32>,
    pub(crate) effort: Option<u8>,
}

/// `[encoding.png] compression` value: either a zlib level (`0..=9`) or a named preset.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum PngCompression {
    Level(u8),
    Named(String),
}

/// `[encoding.png]` table in `config.toml`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PngConfig {
    pub(crate) compression: Option<PngCompression>,
    pub(crate) filter: Option<String>,
}

/// `[notification]` table in `config.toml`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NotificationConfig {
    /// Shell command to run when the notification is clicked.
    pub(crate) action: Option<String>,
    /// Notification icon name (e.g. `"camera-photo"`).
    pub(crate) icon: Option<String>,
    /// Duration in milliseconds. `-1` = never expire, `0` = server default.
    pub(crate) timeout_ms: Option<i32>,
    /// Application name shown in the notification.
    pub(crate) app_name: Option<String>,
    /// Title for the success notification.
    pub(crate) success_summary: Option<String>,
    /// Title for the failure notification.
    pub(crate) failure_summary: Option<String>,
    /// XDG sound name to play (e.g. `"message-new-instant"`).
    pub(crate) sound_name: Option<String>,
    /// Transient hint: notification won't persist in notification center.
    pub(crate) transient: Option<bool>,
    /// Notification category hint (e.g. `"transfer.complete"`, `"im.received"`).
    pub(crate) category: Option<String>,
}
