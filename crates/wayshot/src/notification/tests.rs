use std::path::Path;

use super::{build_base_notification, success_body};
use crate::app::ShotResult;
use crate::config::NotificationConfig;

#[test]
fn success_and_failure_notification_defaults() {
    let config = NotificationConfig::default();
    let ok = build_base_notification(&config, true);
    assert_eq!(ok.summary, "Screenshot Taken");
    assert_eq!(ok.appname, "wayshot");
    assert_eq!(ok.timeout, notify_rust::Timeout::Milliseconds(5000));
    assert!(ok.icon.is_empty());
    assert!(ok.hints.is_empty());

    let err = build_base_notification(&config, false);
    assert_eq!(err.summary, "Screenshot Failed");
}

#[test]
fn custom_fields_and_hints_override_defaults() {
    let config = NotificationConfig {
        success_summary: Some("Custom Success".to_string()),
        failure_summary: Some("Custom Failure".to_string()),
        app_name: Some("my-wayshot".to_string()),
        timeout_ms: Some(1234),
        icon: Some("camera-photo".to_string()),
        sound_name: Some("message-new-instant".to_string()),
        transient: Some(true),
        category: Some("transfer.complete".to_string()),
    };
    let ok = build_base_notification(&config, true);
    assert_eq!(ok.summary, "Custom Success");
    assert_eq!(ok.appname, "my-wayshot");
    assert_eq!(ok.timeout, notify_rust::Timeout::Milliseconds(1234));
    assert_eq!(ok.icon, "camera-photo");
    assert!(ok.hints.contains(&notify_rust::Hint::SoundName(
        "message-new-instant".to_string()
    )));
    assert!(ok.hints.contains(&notify_rust::Hint::Transient(true)));
    assert!(ok.hints.contains(&notify_rust::Hint::Category(
        "transfer.complete".to_string()
    )));

    assert_eq!(
        build_base_notification(&config, false).summary,
        "Custom Failure"
    );
}

#[test]
fn success_body_says_where_the_screenshot_went() {
    let output = ShotResult::Output {
        name: "DP-1".to_string(),
    };
    let saved = Path::new("/home/me/Pictures/shot.png");
    assert_eq!(
        success_body(&output, Some(saved)),
        "Screenshot of output 'DP-1' saved to shot.png"
    );
    assert_eq!(
        success_body(&output, None),
        "Screenshot of output 'DP-1' taken"
    );
}
