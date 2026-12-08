//! `wayshot`: native Wayland screenshot CLI for wlroots and `ext-image-copy-capture` compositors.
//!
//! Exit codes:
//! - `0`: success (or stdout closed with `BrokenPipe`).
//! - `1`: runtime, Wayland, encoding, or I/O failure.
//! - `2`: invalid CLI usage or invalid/missing configuration file.

mod app;
mod cli;
#[cfg(feature = "clipboard")]
mod clipboard;
#[cfg(feature = "color_picker")]
mod color_picker;
#[cfg(feature = "completions")]
mod completions;
mod config;
mod encoding;
mod error;
mod listing;
#[cfg(feature = "logger")]
mod logger;
#[cfg(feature = "notifications")]
mod notification;
#[cfg(feature = "selector")]
mod selector;
mod settings;

use std::io::{self, BufWriter};
use std::process::ExitCode;

use clap::Parser;

use crate::config::FileConfig;
use crate::error::AppError;
use crate::settings::Settings;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();

    #[cfg(feature = "completions")]
    if let Some(shell) = cli.completions {
        let stdout = io::stdout();
        let mut out = BufWriter::new(stdout.lock());
        completions::write_completions(shell, &mut out);
        return ExitCode::SUCCESS;
    }

    let file_config = match load_config(&cli) {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    let settings = match Settings::resolve(&cli, &file_config) {
        Ok(settings) => settings,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };

    #[cfg(feature = "logger")]
    logger::init(&settings);

    if let Some(warning) = &settings.encoding_mismatch_warning {
        tracing::warn!("{warning}");
    }

    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());

    match app::run_live(&settings, &mut writer) {
        Ok(()) | Err(AppError::BrokenPipe) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn load_config(cli: &cli::Cli) -> Result<FileConfig, error::ConfigError> {
    if cli.no_config {
        return Ok(FileConfig::default());
    }
    if let Some(path) = cli.config.as_deref() {
        return FileConfig::load_required(path);
    }
    let default = config::default_path();
    Ok(FileConfig::load_optional(&default)?.unwrap_or_default())
}
