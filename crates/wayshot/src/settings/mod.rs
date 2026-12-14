//! Runtime settings resolved from CLI flags, `config.toml`, and built-in defaults.
//!
//! Priority for every setting: explicit CLI flag > config file value > built-in default.
//! After [`Settings::resolve`] returns, nothing downstream inspects [`Cli`] or [`FileConfig`].

use std::env;
use std::path::{Path, PathBuf};

#[cfg(feature = "logger")]
use tracing::Level;
use wayshot_app::parse_slurp_geometry;

use crate::app::CaptureMode;
use crate::cli::Cli;
use crate::config::{self, BaseConfig, FileConfig, FileSection, PngCompression};
use crate::error::UsageError;
use wayshot_app::encoding::{
    DEFAULT_PNG_LEVEL, EncodingFormat, JxlSettings, PngCompressionType, PngFilterType, PngSettings,
};

mod expand;
#[cfg(test)]
mod tests;

pub(crate) use wayshot_app::DEFAULT_FILE_NAME_FORMAT;
/// The top-level operation to perform, fully resolved from CLI + config.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// Print the names of all connected outputs and exit.
    ListOutputs,
    /// Print detailed info about all connected outputs and exit.
    ListOutputsInfo,
    /// Print detailed info about all connected outputs in JSON format and exit.
    ListOutputsJson,
    /// Print the id+title+identifier strings of all active toplevels and exit.
    ListToplevels,
    /// Print the id+title+identifier strings of all active toplevels in JSON format and exit.
    ListToplevelsJson,
    /// Capture a screenshot using the given mode.
    Screenshot(CaptureMode),
}

/// Complete resolved runtime settings for a single `wayshot` invocation.
#[derive(Debug)]
pub(crate) struct Settings {
    /// Top-level operation to execute.
    pub(crate) command: Command,
    /// Whether to render the cursor in the captured image.
    pub(crate) cursor: bool,
    /// Milliseconds to wait before capturing; `None` means no delay.
    pub(crate) delay: Option<u32>,
    /// Final encoding format, after resolving extension / flag / config precedence.
    pub(crate) encoding: EncodingFormat,
    /// Warning emitted after logger initialization if `--encoding` disagreed with `FILE`'s extension.
    pub(crate) encoding_mismatch_warning: Option<String>,
    /// Destination file path, or `None` to skip file output.
    pub(crate) file: Option<PathBuf>,
    /// Write image bytes to stdout.
    pub(crate) stdout_print: bool,
    /// Resolved JPEG-XL encoder settings.
    pub(crate) jxl: JxlSettings,
    /// Resolved PNG encoder settings.
    pub(crate) png: PngSettings,
    /// Resolved log level for `tracing-subscriber`.
    #[cfg(feature = "logger")]
    pub(crate) log_level: Level,
    /// Show desktop notifications after capture.
    #[cfg(feature = "notifications")]
    pub(crate) notifications: bool,
    /// Notification appearance settings.
    #[cfg(feature = "notifications")]
    pub(crate) notification: config::NotificationConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            command: Command::Screenshot(CaptureMode::All),
            cursor: false,
            delay: None,
            encoding: EncodingFormat::Png,
            encoding_mismatch_warning: None,
            file: None,
            stdout_print: false,
            jxl: JxlSettings::default(),
            png: PngSettings::default(),
            #[cfg(feature = "logger")]
            log_level: Level::INFO,
            #[cfg(feature = "notifications")]
            notifications: true,
            #[cfg(feature = "notifications")]
            notification: config::NotificationConfig::default(),
        }
    }
}

impl Settings {
    /// Merges CLI flags, `config.toml`, and built-in defaults into [`Settings`].
    pub(crate) fn resolve(cli: &Cli, config: &FileConfig) -> Result<Self, UsageError> {
        let defaults = Self::default();
        let base = config.base.as_ref();
        let file_section = config.file.as_ref();
        let encoding_cfg = config.encoding.as_ref();

        let cursor = cli.cursor || base.and_then(|b| b.cursor).unwrap_or(defaults.cursor);
        let delay = cli.delay.or_else(|| base.and_then(|b| b.delay));

        let input_encoding: Option<EncodingFormat> =
            cli.file.as_ref().and_then(|p| p.try_into().ok());
        let encoding = cli
            .encoding
            .or(input_encoding)
            .or_else(|| file_section.and_then(|f| f.encoding))
            .unwrap_or(defaults.encoding);

        let encoding_mismatch_warning = input_encoding.filter(|ie| *ie != encoding).map(|ie| {
            format!(
                "Requested encoding '{encoding}' does not match \
                     the file extension '{ie}'. Using the requested encoding."
            )
        });

        let file_name_format = cli
            .file_name_format
            .as_deref()
            .or_else(|| file_section.and_then(|f| f.name_format.as_deref()))
            .unwrap_or(DEFAULT_FILE_NAME_FORMAT);

        let (file, stdout_print) = resolve_outputs(
            cli,
            base,
            file_section,
            file_name_format,
            encoding,
            defaults.stdout_print,
        )?;

        let command = resolve_command(cli, base)?;

        let jxl = resolve_jxl(encoding_cfg.and_then(|e| e.jxl.as_ref()));
        let png = resolve_png(encoding_cfg.and_then(|e| e.png.as_ref()));

        #[cfg(feature = "logger")]
        let log_level = cli
            .log_level
            .unwrap_or_else(|| parse_log_level(base.and_then(|b| b.log_level.as_deref())));

        Ok(Self {
            command,
            cursor,
            delay,
            encoding,
            encoding_mismatch_warning,
            file,
            stdout_print,
            jxl,
            png,
            #[cfg(feature = "logger")]
            log_level,
            #[cfg(feature = "notifications")]
            notifications: !cli.silent
                && base
                    .and_then(|b| b.notifications)
                    .unwrap_or(defaults.notifications),
            #[cfg(feature = "notifications")]
            notification: config.notification.clone().unwrap_or_default(),
        })
    }
}

#[cfg(feature = "logger")]
pub(crate) fn parse_log_level(raw: Option<&str>) -> Level {
    match raw {
        Some("trace") => Level::TRACE,
        Some("debug") => Level::DEBUG,
        Some("info") => Level::INFO,
        Some("warn") => Level::WARN,
        Some("error") => Level::ERROR,
        _ => Level::INFO,
    }
}

pub(crate) fn resolve_jxl(cfg: Option<&config::JxlConfig>) -> JxlSettings {
    let defaults = JxlSettings::default();
    let Some(cfg) = cfg else {
        return defaults;
    };
    JxlSettings {
        lossless: cfg.lossless.unwrap_or(defaults.lossless),
        distance: cfg.distance.unwrap_or(defaults.distance),
        effort: cfg.effort.unwrap_or(defaults.effort).clamp(1, 10),
    }
}

pub(crate) fn resolve_png(cfg: Option<&config::PngConfig>) -> PngSettings {
    let defaults = PngSettings::default();
    let Some(cfg) = cfg else {
        return defaults;
    };
    // Values were validated with the config; anything else falls back to the codec's
    // balanced level and the adaptive filter, as before.
    let compression = match cfg.compression.as_ref() {
        Some(PngCompression::Level(level)) => PngCompressionType::Level(*level),
        Some(PngCompression::Named(name)) => {
            PngCompressionType::from_name(name).unwrap_or(PngCompressionType::Default)
        }
        None => PngCompressionType::Level(DEFAULT_PNG_LEVEL),
    };
    let filter = cfg
        .filter
        .as_deref()
        .and_then(PngFilterType::from_name)
        .unwrap_or(PngFilterType::Adaptive);
    PngSettings {
        compression,
        filter,
    }
}

fn resolve_command(cli: &Cli, base: Option<&BaseConfig>) -> Result<Command, UsageError> {
    if cli.list_outputs {
        return Ok(Command::ListOutputs);
    }
    if cli.list_outputs_json {
        return Ok(Command::ListOutputsJson);
    }
    if cli.list_outputs_info {
        return Ok(Command::ListOutputsInfo);
    }
    if cli.list_toplevels {
        return Ok(Command::ListToplevels);
    }
    if cli.list_toplevels_json {
        return Ok(Command::ListToplevelsJson);
    }

    let output = cli
        .output
        .clone()
        .or_else(|| base.and_then(|b| b.output.clone()));
    let mode = resolve_capture_mode(cli, output)?;
    Ok(Command::Screenshot(mode))
}

fn resolve_capture_mode(cli: &Cli, output: Option<String>) -> Result<CaptureMode, UsageError> {
    if let Some(region_str) = &cli.geometry_string {
        let region = parse_slurp_geometry(region_str)
            .map_err(|e| UsageError::InvalidGeometry(e.to_string()))?;
        return Ok(CaptureMode::GeometryRegion(region));
    }
    if let Some(name) = &cli.toplevel {
        Ok(CaptureMode::Toplevel(name.clone()))
    } else if cli.choose_toplevel {
        Ok(CaptureMode::ChooseToplevel)
    } else if let Some(name) = output {
        Ok(CaptureMode::Output(name))
    } else if cli.choose_output {
        Ok(CaptureMode::ChooseOutput)
    } else {
        Ok(CaptureMode::All)
    }
}

/// The file to write and whether to write stdout. Outputs named on the command line (FILE,
/// `--stdout`) replace the config's `[base] file` / `[base] stdout`.
fn resolve_outputs(
    cli: &Cli,
    base: Option<&BaseConfig>,
    file_section: Option<&FileSection>,
    file_name_format: &str,
    encoding: EncodingFormat,
    default_stdout: bool,
) -> Result<(Option<PathBuf>, bool), UsageError> {
    if let Some(path) = cli.file.as_deref()
        && path.as_os_str() == "-"
    {
        return Err(UsageError::DashFile);
    }
    if cli.file.is_some() || cli.stdout {
        let file = cli
            .file
            .as_deref()
            .map(|path| get_full_file_name(path, file_name_format, encoding))
            .transpose()?;
        return Ok((file, cli.stdout));
    }
    let stdout = base.and_then(|b| b.stdout).unwrap_or(default_stdout);
    // Saving is on unless the config explicitly turns it off.
    if base.and_then(|b| b.file).unwrap_or(true) {
        let dir = file_section
            .and_then(|f| f.path.clone())
            .unwrap_or_else(|| env::current_dir().unwrap_or_default());
        return Ok((
            Some(get_full_file_name(&dir, file_name_format, encoding)?),
            stdout,
        ));
    }
    Ok((None, stdout))
}

/// Converts a relative path to an absolute path rooted at the current working directory.
pub(crate) fn get_absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir().unwrap_or_default().join(path)
    }
}

/// Expands `~` and environment variables (`$NAME`, `${NAME}`) in `path`.
///
/// # Errors
///
/// [`UsageError::UnsetVariable`] naming the first variable that isn't set.
pub(crate) fn get_expanded_path(
    path: &Path,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<PathBuf, UsageError> {
    let text = path.to_string_lossy();
    expand::expand(&text, lookup)
        .map(PathBuf::from)
        .map_err(|name| UsageError::UnsetVariable {
            path: text.into_owned(),
            name,
        })
}

/// Formats the default filename for a screenshot taken now (`strftime` + `.{encoding}`).
pub(crate) fn get_default_file_name(
    filename_format: &str,
    encoding: EncodingFormat,
) -> Result<PathBuf, UsageError> {
    let name = wayshot_app::file_name(filename_format, encoding, &jiff::ZonedDateTime::now())
        .map_err(|e| UsageError::InvalidFileNameFormat {
            format: e.format,
            reason: e.reason,
        })?;
    Ok(PathBuf::from(name))
}

/// Resolves a directory or file path into the full output filename with the chosen extension.
pub(crate) fn get_full_file_name(
    path: &Path,
    filename_format: &str,
    encoding: EncodingFormat,
) -> Result<PathBuf, UsageError> {
    let absolute = get_absolute_path(&get_expanded_path(path, |name| env::var(name).ok())?);
    Ok(if absolute.is_dir() {
        absolute.join(get_default_file_name(filename_format, encoding)?)
    } else {
        let base_dir = absolute
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| env::current_dir().unwrap_or_default());
        let stem = absolute.file_stem().unwrap_or_default().to_string_lossy();
        base_dir.join(format!("{stem}.{encoding}"))
    })
}
