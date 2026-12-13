//! Desktop notifications via `notify-rust` (D-Bus / libnotify).

use std::path::Path;

use notify_rust::{Hint, Notification, Urgency};

use crate::app::ShotResult;
use crate::config::NotificationConfig;
use crate::error::AppError;

#[cfg(test)]
mod tests;

const DEFAULT_TIMEOUT_MS: i32 = 5000;

/// Sends a desktop notification for a completed screenshot. Clicking it does nothing:
/// acting on a notification is the notification daemon's job.
pub(crate) fn send_success(
    result: &ShotResult,
    saved_to: Option<&Path>,
    config: &NotificationConfig,
) {
    let mut notification = build_base_notification(config, true);
    notification.urgency(Urgency::Normal);
    notification.body(&success_body(result, saved_to));
    let _ = notification.show();
}

/// Formats the notification body, reporting "saved" only when a file was actually written.
pub(crate) fn success_body(result: &ShotResult, saved_to: Option<&Path>) -> String {
    let what = match result {
        ShotResult::Output { name } => format!("Screenshot of output '{name}'"),
        ShotResult::Toplevel { identifier } => format!("Screenshot of toplevel '{identifier}'"),
        ShotResult::Area => "Screenshot of selected area".to_string(),
        ShotResult::All => "Screenshot of all outputs".to_string(),
    };
    match saved_to {
        Some(path) => {
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy();
            format!("{what} saved to {name}")
        }
        None => format!("{what} taken"),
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
