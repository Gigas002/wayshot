//! Runtime settings resolved from CLI flags, `config.toml`, and built-in defaults.
//!
//! Priority for every setting: explicit CLI flag > config file value > built-in default.
//! After [`Settings::resolve`] returns, nothing downstream inspects [`Cli`] or [`FileConfig`].

use std::env;
use std::path::{Path, PathBuf};

use image::codecs::png::{CompressionType, FilterType};
#[cfg(feature = "logger")]
use tracing::Level;
use wayshot_core::parse_slurp_geometry;

use crate::app::CaptureMode;
use crate::cli::Cli;
use crate::config::{self, BaseConfig, FileConfig, FileSection, PngCompression};
use crate::encoding::{DEFAULT_PNG_LEVEL, EncodingFormat, JxlSettings, PngSettings};
use crate::error::UsageError;

#[cfg(test)]
mod tests;

/// Built-in `strftime` pattern for auto-named screenshots.
pub(crate) const DEFAULT_FILE_NAME_FORMAT: &str = "wayshot-%Y_%m_%d-%H_%M_%S";
/// Built-in foreground color for interactive region selection.
#[cfg(feature = "selector")]
pub(crate) const DEFAULT_GEOMETRY_FOREGROUND: &str = "#000000ff";
/// Built-in background color for interactive region selection.
#[cfg(feature = "selector")]
pub(crate) const DEFAULT_GEOMETRY_BACKGROUND: &str = "#66666680";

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
    /// Pick a pixel color interactively and exit.
    #[cfg(feature = "color_picker")]
    ColorPicker(crate::cli::ColorFormat),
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
    /// When true, freeze the screen before region/point selection; when false, select live.
    pub(crate) freeze: bool,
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
    /// Copy encoded image to the Wayland clipboard.
    #[cfg(feature = "clipboard")]
    pub(crate) clipboard: bool,
    /// Show desktop notifications after capture.
    #[cfg(feature = "notifications")]
    pub(crate) notifications: bool,
    /// Notification appearance and click-action settings.
    #[cfg(feature = "notifications")]
    pub(crate) notification: config::NotificationConfig,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            command: Command::Screenshot(CaptureMode::All),
            cursor: false,
            freeze: true,
            delay: None,
            encoding: EncodingFormat::Png,
            encoding_mismatch_warning: None,
            file: None,
            stdout_print: false,
            jxl: JxlSettings::default(),
            png: PngSettings::default(),
            #[cfg(feature = "logger")]
            log_level: Level::INFO,
            #[cfg(feature = "clipboard")]
            clipboard: false,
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
        let geometry = config.geometry.as_ref();
        let encoding_cfg = config.encoding.as_ref();

        let cursor = cli.cursor || base.and_then(|b| b.cursor).unwrap_or(defaults.cursor);
        let freeze = !cli.no_freeze && base.and_then(|b| b.freeze).unwrap_or(defaults.freeze);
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

        let mut stdout_print = base.and_then(|b| b.stdout).unwrap_or(defaults.stdout_print);
        let file = resolve_output_file(
            cli.file.as_deref(),
            base,
            file_section,
            file_name_format,
            encoding,
            &mut stdout_print,
        )?;

        let command = resolve_command(cli, base, geometry)?;

        let jxl = resolve_jxl(encoding_cfg.and_then(|e| e.jxl.as_ref()));
        let png = resolve_png(encoding_cfg.and_then(|e| e.png.as_ref()));

        #[cfg(feature = "logger")]
        let log_level = cli
            .log_level
            .unwrap_or_else(|| parse_log_level(base.and_then(|b| b.log_level.as_deref())));

        Ok(Self {
            command,
            cursor,
            freeze,
            delay,
            encoding,
            encoding_mismatch_warning,
            file,
            stdout_print,
            jxl,
            png,
            #[cfg(feature = "logger")]
            log_level,
            #[cfg(feature = "clipboard")]
            clipboard: cli.clipboard
                || base.and_then(|b| b.clipboard).unwrap_or(defaults.clipboard),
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
    let compression = match cfg.compression.as_ref() {
        Some(PngCompression::Level(level)) if *level <= 9 => CompressionType::Level(*level),
        Some(PngCompression::Level(_)) => CompressionType::Default,
        Some(PngCompression::Named(name)) => match name.as_str() {
            "default" => CompressionType::Default,
            "best" => CompressionType::Best,
            "fast" => CompressionType::Fast,
            "none" | "uncompressed" => CompressionType::Uncompressed,
            _ => CompressionType::Default,
        },
        None => CompressionType::Level(DEFAULT_PNG_LEVEL),
    };
    let filter = match cfg.filter.as_deref() {
        Some("none") => FilterType::NoFilter,
        Some("sub") => FilterType::Sub,
        Some("up") => FilterType::Up,
        Some("avg") => FilterType::Avg,
        Some("paeth") => FilterType::Paeth,
        Some("adaptive") => FilterType::Adaptive,
        _ => FilterType::Adaptive,
    };
    PngSettings {
        compression,
        filter,
    }
}

fn resolve_command(
    cli: &Cli,
    base: Option<&BaseConfig>,
    geometry: Option<&config::GeometryConfig>,
) -> Result<Command, UsageError> {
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
    #[cfg(feature = "color_picker")]
    if let Some(fmt) = cli.color {
        return Ok(Command::ColorPicker(fmt));
    }

    let output = cli
        .output
        .clone()
        .or_else(|| base.and_then(|b| b.output.clone()));
    let mode = resolve_capture_mode(cli, base, geometry, output)?;
    Ok(Command::Screenshot(mode))
}

fn resolve_capture_mode(
    cli: &Cli,
    base: Option<&BaseConfig>,
    geometry: Option<&config::GeometryConfig>,
    output: Option<String>,
) -> Result<CaptureMode, UsageError> {
    if let Some(region_str) = &cli.geometry_string {
        let region = parse_slurp_geometry(region_str)
            .map_err(|e| UsageError::InvalidGeometry(e.to_string()))?;
        return Ok(CaptureMode::GeometryRegion(region));
    }
    if cli.geometry {
        #[cfg(feature = "selector")]
        {
            // `[base] geometry_*_color` (older key names) count when `[geometry]` omits them.
            let foreground_color = cli
                .geometry_foreground_color
                .clone()
                .or_else(|| geometry.and_then(|g| g.foreground_color.clone()))
                .or_else(|| base.and_then(|b| b.geometry_foreground_color.clone()))
                .or_else(|| Some(DEFAULT_GEOMETRY_FOREGROUND.to_string()));
            let background_color = cli
                .geometry_background_color
                .clone()
                .or_else(|| geometry.and_then(|g| g.background_color.clone()))
                .or_else(|| base.and_then(|b| b.geometry_background_color.clone()))
                .or_else(|| Some(DEFAULT_GEOMETRY_BACKGROUND.to_string()));
            return Ok(CaptureMode::Geometry {
                foreground_color,
                background_color,
            });
        }
        #[cfg(not(feature = "selector"))]
        return Err(UsageError::SelectorUnavailable);
    }
    #[cfg(not(feature = "selector"))]
    let _ = (base, geometry);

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

fn resolve_output_file(
    cli_file: Option<&Path>,
    base: Option<&BaseConfig>,
    file_section: Option<&FileSection>,
    file_name_format: &str,
    encoding: EncodingFormat,
    stdout_print: &mut bool,
) -> Result<Option<PathBuf>, UsageError> {
    if let Some(path) = cli_file {
        if path.to_string_lossy() == "-" {
            *stdout_print = true;
            return Ok(None);
        }
        return get_full_file_name(path, file_name_format, encoding).map(Some);
    }
    // Saving is on unless the config explicitly turns it off.
    if base.and_then(|b| b.file).unwrap_or(true) {
        let dir = file_section
            .and_then(|f| f.path.clone())
            .unwrap_or_else(|| env::current_dir().unwrap_or_default());
        return get_full_file_name(&dir, file_name_format, encoding).map(Some);
    }
    Ok(None)
}

/// Converts a relative path to an absolute path rooted at the current working directory.
pub(crate) fn get_absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir().unwrap_or_default().join(path)
    }
}

/// Expands `~` and environment variables in `path`, falling back to `current_dir` on error.
pub(crate) fn get_expanded_path(path: &Path) -> PathBuf {
    let path_str = path.to_string_lossy();
    match shellexpand::full(&path_str) {
        Ok(expanded) => PathBuf::from(expanded.into_owned()),
        Err(_) => env::current_dir().unwrap_or_default(),
    }
}

/// Formats the default filename for a screenshot taken now (`strftime` + `.{encoding}`).
pub(crate) fn get_default_file_name(
    filename_format: &str,
    encoding: EncodingFormat,
) -> Result<PathBuf, UsageError> {
    let now = jiff::ZonedDateTime::now();
    let name = jiff::fmt::strtime::format(filename_format, &now).map_err(|e| {
        UsageError::InvalidFileNameFormat {
            format: filename_format.to_string(),
            reason: e.to_string(),
        }
    })?;
    Ok(PathBuf::from(format!("{name}.{encoding}")))
}

/// Resolves a directory or file path into the full output filename with the chosen extension.
pub(crate) fn get_full_file_name(
    path: &Path,
    filename_format: &str,
    encoding: EncodingFormat,
) -> Result<PathBuf, UsageError> {
    let absolute = get_absolute_path(&get_expanded_path(path));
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
