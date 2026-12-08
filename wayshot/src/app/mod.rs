//! Application orchestration behind the [`Backend`] port trait.
//!
//! [`run`] executes every CLI command purely against a [`Backend`] and an `impl Write`
//! sink, so all application flows can be unit-tested headlessly with a fake backend.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use dialoguer::{FuzzySelect, theme::ColorfulTheme};
use image::DynamicImage;
use libwayshot::{LogicalRegion, WayshotConnection};

#[cfg(feature = "clipboard")]
use crate::clipboard;
#[cfg(feature = "color_picker")]
use crate::color_picker;
#[cfg(feature = "notifications")]
use crate::config::NotificationConfig;
use crate::encoding;
#[cfg(feature = "clipboard")]
use crate::encoding::EncodingFormat;
use crate::error::{AppError, map_io};
use crate::listing::{
    DisplayInfo, PositionInfo, SizeInfo, ToplevelInfo, write_outputs, write_outputs_info,
    write_outputs_json, write_toplevels, write_toplevels_json,
};
#[cfg(feature = "notifications")]
use crate::notification::{self, Delivery};
#[cfg(feature = "selector")]
use crate::selector;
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
    /// Interactive area/region selection via `libwaysip`.
    #[cfg(feature = "selector")]
    Geometry {
        foreground_color: Option<String>,
        background_color: Option<String>,
    },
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
    fn capture(
        &mut self,
        mode: &CaptureMode,
        cursor: bool,
        freeze: bool,
    ) -> Result<(DynamicImage, ShotResult), AppError>;
    #[cfg(feature = "color_picker")]
    fn pick_pixel(&mut self, freeze: bool) -> Result<[u8; 4], AppError>;
    fn write_file(&mut self, path: &Path, bytes: &[u8]) -> Result<(), AppError>;
    #[cfg(feature = "clipboard")]
    fn copy_to_clipboard(
        &mut self,
        bytes: Vec<u8>,
        encoding: EncodingFormat,
    ) -> Result<(), AppError>;
    #[cfg(feature = "notifications")]
    fn notify_success(
        &mut self,
        result: &ShotResult,
        delivery: Delivery<'_>,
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
        #[cfg(feature = "color_picker")]
        Command::ColorPicker(format) => {
            let rgba = backend.pick_pixel(settings.freeze)?;
            color_picker::write_color(rgba, *format, out)
        }
        Command::Screenshot(mode) => {
            if let Some(ms) = settings.delay {
                backend.sleep(Duration::from_millis(u64::from(ms)));
            }
            match backend.capture(mode, settings.cursor, settings.freeze) {
                Ok((image_buffer, shot_result)) => {
                    let encoded = encoding::encode_image(
                        &image_buffer,
                        settings.encoding,
                        &settings.jxl,
                        &settings.png,
                    )?;

                    if let Some(path) = settings.file.as_deref() {
                        backend.write_file(path, &encoded)?;
                    }

                    if settings.stdout_print {
                        out.write_all(&encoded).map_err(map_io)?;
                        out.flush().map_err(map_io)?;
                    }

                    #[cfg(feature = "clipboard")]
                    if settings.clipboard {
                        backend.copy_to_clipboard(encoded, settings.encoding)?;
                    }

                    #[cfg(feature = "notifications")]
                    if settings.notifications {
                        backend.notify_success(
                            &shot_result,
                            Delivery {
                                saved_to: settings.file.as_deref(),
                                #[cfg(feature = "clipboard")]
                                clipboard: settings.clipboard,
                                #[cfg(not(feature = "clipboard"))]
                                clipboard: false,
                            },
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
pub(crate) fn run_live(settings: &Settings, out: &mut impl Write) -> Result<(), AppError> {
    let mut backend = WaylandBackend::connect()?;
    run(settings, &mut backend, out)
}

/// Production [`Backend`] talking to Wayland via `libwayshot` and OS services.
pub(crate) struct WaylandBackend {
    conn: WayshotConnection,
}

impl WaylandBackend {
    pub(crate) fn connect() -> Result<Self, AppError> {
        Ok(Self {
            conn: WayshotConnection::new()?,
        })
    }
}

impl Backend for WaylandBackend {
    fn outputs(&self) -> Vec<DisplayInfo> {
        self.conn
            .get_all_outputs()
            .iter()
            .map(|output| DisplayInfo {
                name: output.name.clone(),
                description: output.description.clone(),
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
            })
            .collect()
    }

    fn toplevels(&self) -> Vec<ToplevelInfo> {
        self.conn
            .get_all_toplevels()
            .iter()
            .filter(|t| t.active)
            .map(|tl| ToplevelInfo {
                title: tl.title.clone(),
                app_id: tl.app_id.clone(),
                identifier: tl.identifier.clone(),
            })
            .collect()
    }

    #[cfg_attr(not(feature = "selector"), allow(unused_variables))]
    fn capture(
        &mut self,
        mode: &CaptureMode,
        cursor: bool,
        freeze: bool,
    ) -> Result<(DynamicImage, ShotResult), AppError> {
        match mode {
            #[cfg(feature = "selector")]
            CaptureMode::Geometry {
                foreground_color,
                background_color,
            } => capture_geometry(
                &self.conn,
                cursor,
                freeze,
                foreground_color.clone(),
                background_color.clone(),
            ),
            CaptureMode::GeometryRegion(region) => {
                let image = self.conn.screenshot(*region, cursor)?;
                Ok((image, ShotResult::Area))
            }
            CaptureMode::Toplevel(identifier) => {
                let toplevel = self
                    .conn
                    .get_all_toplevels()
                    .iter()
                    .filter(|t| t.active)
                    .find(|t| t.identifier == *identifier)
                    .ok_or_else(|| {
                        AppError::NotFound(format!("No toplevel window matched '{identifier}'"))
                    })?;
                Ok((
                    self.conn.screenshot_toplevel(toplevel, cursor)?,
                    ShotResult::Toplevel {
                        identifier: identifier.clone(),
                    },
                ))
            }
            CaptureMode::ChooseToplevel => {
                let active: Vec<_> = self
                    .conn
                    .get_all_toplevels()
                    .iter()
                    .filter(|t| t.active)
                    .collect();
                if active.is_empty() {
                    return Err(AppError::NotFound(
                        "No active toplevel windows found!".to_string(),
                    ));
                }
                let names: Vec<String> = active.iter().map(|t| t.id_and_title()).collect();
                let idx = fuzzy_select(&names).ok_or_else(|| {
                    AppError::Selection("No toplevel window selected!".to_string())
                })?;
                Ok((
                    self.conn.screenshot_toplevel(active[idx], cursor)?,
                    ShotResult::Toplevel {
                        identifier: names[idx].clone(),
                    },
                ))
            }
            CaptureMode::Output(name) => {
                let output = self
                    .conn
                    .get_all_outputs()
                    .iter()
                    .find(|o| o.name == *name)
                    .ok_or_else(|| AppError::NotFound(format!("No output named '{name}' found")))?;
                Ok((
                    self.conn.screenshot_single_output(output, cursor)?,
                    ShotResult::Output { name: name.clone() },
                ))
            }
            CaptureMode::ChooseOutput => {
                let outputs = self.conn.get_all_outputs();
                let names: Vec<&str> = outputs.iter().map(|o| o.name.as_str()).collect();
                let idx = fuzzy_select(&names)
                    .ok_or_else(|| AppError::Selection("No output selected!".to_string()))?;
                Ok((
                    self.conn.screenshot_single_output(&outputs[idx], cursor)?,
                    ShotResult::Output {
                        name: names[idx].to_string(),
                    },
                ))
            }
            CaptureMode::All => Ok((self.conn.screenshot_all(cursor)?, ShotResult::All)),
        }
    }

    #[cfg(feature = "color_picker")]
    fn pick_pixel(&mut self, freeze: bool) -> Result<[u8; 4], AppError> {
        let image = (if freeze {
            self.conn.screenshot_freeze(
                |w_conn| {
                    selector::get_region_point(w_conn)
                        .map_err(libwayshot::Error::FreezeCallbackError)
                },
                false,
            )?
        } else {
            let region = selector::get_region_point(&self.conn).map_err(AppError::Selection)?;
            self.conn.screenshot(region, false)?
        })
        .to_rgba8();
        Ok(image.get_pixel(0, 0).0)
    }

    fn write_file(&mut self, path: &Path, bytes: &[u8]) -> Result<(), AppError> {
        std::fs::write(path, bytes).map_err(|source| AppError::WriteFile {
            path: path.to_path_buf(),
            source,
        })
    }

    #[cfg(feature = "clipboard")]
    fn copy_to_clipboard(
        &mut self,
        bytes: Vec<u8>,
        encoding: EncodingFormat,
    ) -> Result<(), AppError> {
        clipboard::copy_to_clipboard(bytes, encoding)
    }

    #[cfg(feature = "notifications")]
    fn notify_success(
        &mut self,
        result: &ShotResult,
        delivery: Delivery<'_>,
        config: &NotificationConfig,
    ) {
        notification::send_success(result, delivery, config);
    }

    #[cfg(feature = "notifications")]
    fn notify_failure(&mut self, error: &AppError, config: &NotificationConfig) {
        notification::send_failure(error, config);
    }

    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

#[cfg(feature = "selector")]
fn capture_geometry(
    conn: &WayshotConnection,
    cursor: bool,
    freeze: bool,
    foreground_color: Option<String>,
    background_color: Option<String>,
) -> Result<(DynamicImage, ShotResult), AppError> {
    let image = if freeze {
        conn.screenshot_freeze(
            move |w_conn| {
                selector::get_region_area(
                    w_conn,
                    foreground_color.clone(),
                    background_color.clone(),
                )
                .map_err(libwayshot::Error::FreezeCallbackError)
            },
            cursor,
        )?
    } else {
        let region = selector::get_region_area(conn, foreground_color, background_color)
            .map_err(AppError::Selection)?;
        conn.screenshot(region, cursor)?
    };
    Ok((image, ShotResult::Area))
}

fn fuzzy_select<T: ToString + std::fmt::Display>(items: &[T]) -> Option<usize> {
    FuzzySelect::with_theme(&ColorfulTheme::default())
        .with_prompt("Choose Screen")
        .default(0)
        .items(items)
        .interact()
        .ok()
}
