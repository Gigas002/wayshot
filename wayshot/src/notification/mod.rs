//! Desktop notifications via `notify-rust` (D-Bus / libnotify).

use std::path::Path;
use std::process::Command;

use notify_rust::{Hint, Notification, Urgency};

use crate::app::ShotResult;
use crate::config::NotificationConfig;
use crate::error::AppError;

#[cfg(test)]
mod tests;

const DEFAULT_TIMEOUT_MS: i32 = 5000;

/// Describes where the captured screenshot was delivered, for the notification body.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Delivery<'a> {
    pub(crate) saved_to: Option<&'a Path>,
    pub(crate) clipboard: bool,
}

/// Sends a desktop notification for a completed screenshot, forking a child to listen for
/// the "Open Folder" click action when a file was saved.
pub(crate) fn send_success(
    result: &ShotResult,
    delivery: Delivery<'_>,
    config: &NotificationConfig,
) {
    let mut notification = build_base_notification(config, true);
    notification.urgency(Urgency::Normal);
    notification.body(&success_body(result, &delivery));

    if let Some(path) = delivery.saved_to {
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();

        notification.action("open_location", "Open Folder");
        notification.action("default", "Open Folder");

        #[allow(unsafe_code)]
        // SAFETY: `wayshot` is single-threaded at notification time (capture threads have
        // joined); the child waits for a D-Bus notification action and exits cleanly.
        let pid = unsafe { libc::fork() };
        match pid {
            0 => {
                if let Ok(handle) = notification.show() {
                    handle.wait_for_action(|action| {
                        if action == "open_location" || action == "default" {
                            let _ = open_folder_command(config, &dir)
                                .stdout(std::process::Stdio::null())
                                .stderr(std::process::Stdio::null())
                                .spawn();
                        }
                    });
                }
                std::process::exit(0);
            }
            -1 => {
                let e = std::io::Error::last_os_error();
                tracing::error!("Fork failed for notification action: {}", e);
                let _ = notification.show();
            }
            _ => {}
        }
    } else {
        let _ = notification.show();
    }
}

/// Formats the notification body, reporting "saved" only when a file was actually written.
pub(crate) fn success_body(result: &ShotResult, delivery: &Delivery<'_>) -> String {
    let what = match result {
        ShotResult::Output { name } => format!("Screenshot of output '{name}'"),
        ShotResult::Toplevel { identifier } => format!("Screenshot of toplevel '{identifier}'"),
        ShotResult::Area => "Screenshot of selected area".to_string(),
        ShotResult::All => "Screenshot of all outputs".to_string(),
    };
    match (delivery.saved_to, delivery.clipboard) {
        (Some(path), clipboard) => {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            let copied = if clipboard { " and copied" } else { "" };
            format!("{what} saved to {name}{copied}")
        }
        (None, true) => format!("{what} copied to the clipboard"),
        (None, false) => format!("{what} taken"),
    }
}

/// Builds the "Open Folder" command. The default invokes `xdg-open` directly without a shell;
/// an explicit `[notification] action` is executed via `sh -c` as documented.
pub(crate) fn open_folder_command(config: &NotificationConfig, dir: &Path) -> Command {
    match &config.action {
        Some(custom) => {
            let mut command = Command::new("sh");
            command.args(["-c", custom]);
            command
        }
        None => {
            let mut command = Command::new("xdg-open");
            command.arg(dir);
            command
        }
    }
}

/// Sends a critical desktop notification describing a capture failure.
pub(crate) fn send_failure(error: &AppError, config: &NotificationConfig) {
    let _ = build_base_notification(config, false)
        .urgency(Urgency::Critical)
        .body(&error.to_string())
        .show();
}

pub(crate) fn build_base_notification(
    config: &NotificationConfig,
    is_success: bool,
) -> Notification {
    let default_summary = if is_success {
        "Screenshot Taken"
    } else {
        "Screenshot Failed"
    };
    let summary = if is_success {
        config.success_summary.as_deref().unwrap_or(default_summary)
    } else {
        config.failure_summary.as_deref().unwrap_or(default_summary)
    };

    let mut n = Notification::new();
    n.summary(summary)
        .appname(config.app_name.as_deref().unwrap_or("wayshot"))
        .timeout(config.timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS));

    if let Some(icon) = &config.icon {
        n.icon(icon);
    }

    if let Some(sound) = &config.sound_name {
        n.sound_name(sound);
    }

    if let Some(transient) = config.transient {
        n.hint(Hint::Transient(transient));
    }

    if let Some(category) = &config.category {
        n.hint(Hint::Category(category.clone()));
    }

    n
}
