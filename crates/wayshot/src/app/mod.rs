//! Application orchestration behind the [`Backend`] port trait.
//!
//! [`run`] executes every CLI command purely against a [`Backend`] and an `impl Write`
//! sink, so all application flows can be unit-tested headlessly with a fake backend.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use dialoguer::{FuzzySelect, theme::ColorfulTheme};
use wayshot_app::LogicalRegion;
use wayshot_app::{Backend as _, Request, Target};

#[cfg(feature = "notifications")]
use crate::config::NotificationConfig;
use crate::error::{AppError, map_io};
use crate::listing::{
    DisplayInfo, PositionInfo, SizeInfo, ToplevelInfo, write_outputs, write_outputs_info,
    write_outputs_json, write_toplevels, write_toplevels_json,
};
#[cfg(feature = "notifications")]
use crate::notification;
use crate::settings::{Command, Settings};

#[cfg(test)]
mod tests;

/// Describes what was captured, used to build the notification body.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(feature = "notifications"), allow(dead_code))]
pub(crate) enum ShotResult {
    Output { name: String },
    Toplevel { identifier: String },
    Area,
    All,
}

/// How the screenshot target is determined.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CaptureMode {
    /// A fixed region parsed from a slurp/waysip geometry string.
    GeometryRegion(LogicalRegion),
    /// A specific toplevel window by its identifier string.
    Toplevel(String),
    /// Interactive fuzzy-select from active toplevel windows.
    ChooseToplevel,
    /// A named output/display.
    Output(String),
    /// Interactive fuzzy-select from available outputs.
    ChooseOutput,
    /// Every connected output at once.
    All,
}

/// Side-effect port implemented by [`WaylandBackend`] in production and fakes in unit tests.
pub(crate) trait Backend {
    fn outputs(&self) -> Vec<DisplayInfo>;
    fn toplevels(&self) -> Vec<ToplevelInfo>;
    /// `mode`'s screenshot, encoded as `settings` asks, and what it shows.
    fn screenshot(
        &mut self,
        mode: &CaptureMode,
        settings: &Settings,
    ) -> Result<(Vec<u8>, ShotResult), AppError>;
    fn write_file(&mut self, path: &Path, bytes: &[u8]) -> Result<(), AppError>;
    #[cfg(feature = "notifications")]
    fn notify_success(
        &mut self,
        result: &ShotResult,
        saved_to: Option<&Path>,
        config: &NotificationConfig,
    );
    #[cfg(feature = "notifications")]
    fn notify_failure(&mut self, error: &AppError, config: &NotificationConfig);
    fn sleep(&mut self, duration: Duration);
}

/// Runs the command in `settings` using `backend`, writing stdout output to `out`.
pub(crate) fn run(
    settings: &Settings,
    backend: &mut impl Backend,
    out: &mut impl Write,
) -> Result<(), AppError> {
    match &settings.command {
        Command::ListOutputs => write_outputs(&backend.outputs(), out),
        Command::ListOutputsInfo => write_outputs_info(&backend.outputs(), out),
        Command::ListOutputsJson => write_outputs_json(&backend.outputs(), out),
        Command::ListToplevels => write_toplevels(&backend.toplevels(), out),
        Command::ListToplevelsJson => write_toplevels_json(&backend.toplevels(), out),
        Command::Screenshot(mode) => {
            if let Some(ms) = settings.delay {
                backend.sleep(Duration::from_millis(u64::from(ms)));
            }
            match backend.screenshot(mode, settings) {
                Ok((encoded, shot_result)) => {
                    if let Some(path) = settings.file.as_deref() {
                        backend.write_file(path, &encoded)?;
                    }

                    if settings.stdout_print {
                        out.write_all(&encoded).map_err(map_io)?;
                        out.flush().map_err(map_io)?;
                    }

                    #[cfg(feature = "notifications")]
                    if settings.notifications {
                        backend.notify_success(
                            &shot_result,
                            settings.file.as_deref(),
                            &settings.notification,
                        );
                    }
                    #[cfg(not(feature = "notifications"))]
                    let _ = shot_result;

                    Ok(())
                }
                Err(e) => {
                    #[cfg(feature = "notifications")]
                    if settings.notifications {
                        backend.notify_failure(&e, &settings.notification);
                    }
                    Err(e)
                }
            }
        }
    }
}

/// Connects to the active Wayland compositor and runs `settings` against [`WaylandBackend`].
///
/// Listing outputs needs no capture: where the compositor has none, the outputs are listed
/// all the same.
pub(crate) fn run_live(settings: &Settings, out: &mut impl Write) -> Result<(), AppError> {
    let mut backend = match settings.command {
        Command::ListOutputs | Command::ListOutputsInfo | Command::ListOutputsJson => {
            WaylandBackend::connect_for_outputs()?
        }
        _ => WaylandBackend::connect()?,
    };
    run(settings, &mut backend, out)
}

/// Production [`Backend`]: wayshot-app's capture of the running desktop (Wayland, or with
/// `kwin` KWin's ScreenShot2), and the OS services.
pub(crate) struct WaylandBackend {
    app: wayshot_app::SystemBackend,
}

impl WaylandBackend {
    pub(crate) fn connect() -> Result<Self, AppError> {
        Ok(Self {
            app: wayshot_app::SystemBackend::connect()?,
        })
    }

    pub(crate) fn connect_for_outputs() -> Result<Self, AppError> {
        Ok(Self {
            app: wayshot_app::SystemBackend::connect_for_outputs()?,
        })
    }

    /// What `mode` captures, asking the user to choose where it says so.
    fn target(&self, mode: &CaptureMode) -> Result<(Target, ShotResult), AppError> {
        Ok(match mode {
            CaptureMode::GeometryRegion(region) => (Target::Region(*region), ShotResult::Area),
            CaptureMode::Toplevel(identifier) => (
                Target::Toplevel(identifier.clone()),
                ShotResult::Toplevel {
                    identifier: identifier.clone(),
                },
            ),
            CaptureMode::ChooseToplevel => {
                let toplevels = self.app.toplevels();
                if toplevels.is_empty() {
                    return Err(AppError::NotFound(
                        "No active toplevel windows found!".to_string(),
                    ));
                }
                let names: Vec<String> = toplevels
                    .iter()
                    .map(|t| format!("{} {}", t.app_id, t.title))
                    .collect();
                let idx = fuzzy_select(&names).ok_or_else(|| {
                    AppError::Selection("No toplevel window selected!".to_string())
                })?;
                (
                    Target::Toplevel(toplevels[idx].identifier.clone()),
                    ShotResult::Toplevel {
                        identifier: names[idx].clone(),
                    },
                )
            }
            CaptureMode::Output(name) => (
                Target::Output(name.clone()),
                ShotResult::Output { name: name.clone() },
            ),
            CaptureMode::ChooseOutput => {
                let names: Vec<String> = self.app.outputs().into_iter().map(|o| o.name).collect();
                let idx = fuzzy_select(&names)
                    .ok_or_else(|| AppError::Selection("No output selected!".to_string()))?;
                (
                    Target::Output(names[idx].clone()),
                    ShotResult::Output {
                        name: names[idx].clone(),
                    },
                )
            }
            CaptureMode::All => (Target::All, ShotResult::All),
        })
    }
}

impl Backend for WaylandBackend {
    fn outputs(&self) -> Vec<DisplayInfo> {
        self.app
            .outputs()
            .into_iter()
            .map(|output| DisplayInfo {
                size: SizeInfo {
                    width: output.physical_size.width,
                    height: output.physical_size.height,
                },
                logical_size: SizeInfo {
                    width: output.logical_region.inner.size.width,
                    height: output.logical_region.inner.size.height,
                },
                position: PositionInfo {
                    x: output.logical_region.inner.position.x,
                    y: output.logical_region.inner.position.y,
                },
                name: output.name,
                description: output.description,
            })
            .collect()
    }

    fn toplevels(&self) -> Vec<ToplevelInfo> {
        self.app
            .toplevels()
            .into_iter()
            .map(|tl| ToplevelInfo {
                title: tl.title,
                app_id: tl.app_id,
                identifier: tl.identifier,
            })
            .collect()
    }

    fn screenshot(
        &mut self,
        mode: &CaptureMode,
        settings: &Settings,
    ) -> Result<(Vec<u8>, ShotResult), AppError> {
        let (target, shot_result) = self.target(mode)?;
        let request = Request {
            target,
            cursor: settings.cursor,
            encoding: settings.encoding,
            png: settings.png.clone(),
            jxl: settings.jxl.clone(),
        };
        Ok((
            wayshot_app::screenshot(&mut self.app, &request)?,
            shot_result,
        ))
    }

    fn write_file(&mut self, path: &Path, bytes: &[u8]) -> Result<(), AppError> {
        std::fs::write(path, bytes).map_err(|source| AppError::WriteFile {
            path: path.to_path_buf(),
            source,
        })
    }

    #[cfg(feature = "notifications")]
    fn notify_success(
        &mut self,
        result: &ShotResult,
        saved_to: Option<&Path>,
        config: &NotificationConfig,
    ) {
        notification::send_success(result, saved_to, config);
    }

    #[cfg(feature = "notifications")]
    fn notify_failure(&mut self, error: &AppError, config: &NotificationConfig) {
        notification::send_failure(error, config);
    }

    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

fn fuzzy_select<T: ToString + std::fmt::Display>(items: &[T]) -> Option<usize> {
    FuzzySelect::with_theme(&ColorfulTheme::default())
        .with_prompt("Choose Screen")
        .default(0)
        .items(items)
        .interact()
        .ok()
}
