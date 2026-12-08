use super::{
    DisplayInfo, PositionInfo, SizeInfo, ToplevelInfo, write_outputs, write_outputs_info,
    write_outputs_json, write_toplevels, write_toplevels_json,
};

fn sample_output() -> DisplayInfo {
    DisplayInfo {
        name: "eDP-1".to_string(),
        description: "Built-in display".to_string(),
        size: SizeInfo {
            width: 1920,
            height: 1080,
        },
        logical_size: SizeInfo {
            width: 1920,
            height: 1080,
        },
        position: PositionInfo { x: 0, y: 0 },
    }
}

#[test]
fn display_info_serializes_with_expected_shape() {
    let info = sample_output();
    let value = serde_json::to_value(&info).expect("should serialize");
    assert_eq!(value["name"], "eDP-1");
    assert_eq!(value["description"], "Built-in display");
    assert_eq!(value["size"]["width"], 1920);
    assert_eq!(value["size"]["height"], 1080);
    assert_eq!(value["logical_size"]["width"], 1920);
    assert_eq!(value["position"]["x"], 0);
    assert_eq!(value["position"]["y"], 0);
}

#[test]
fn toplevel_info_serializes_with_expected_shape() {
    let info = ToplevelInfo {
        title: "Terminal".to_string(),
        app_id: "org.example.Terminal".to_string(),
        identifier: "abc123".to_string(),
    };
    let value = serde_json::to_value(&info).expect("should serialize");
    assert_eq!(value["title"], "Terminal");
    assert_eq!(value["app_id"], "org.example.Terminal");
    assert_eq!(value["identifier"], "abc123");
}

#[test]
fn size_info_generic_over_float() {
    let size: SizeInfo<f64> = SizeInfo {
        width: 1.5,
        height: 2.5,
    };
    let value = serde_json::to_value(size).expect("should serialize");
    assert_eq!(value["width"], 1.5);
    assert_eq!(value["height"], 2.5);
}

#[test]
fn writers_emit_expected_plain_and_json_formats() {
    let outputs = [sample_output()];
    let mut buf = Vec::new();
    write_outputs(&outputs, &mut buf).unwrap();
    assert_eq!(String::from_utf8(buf).unwrap(), "eDP-1\n");

    let mut buf = Vec::new();
    write_outputs_info(&outputs, &mut buf).unwrap();
    let info = String::from_utf8(buf).unwrap();
    assert!(info.contains("eDP-1\n"));
    assert!(info.contains("description: Built-in display\n"));
    assert!(info.contains("    Size: 1920,1080\n"));
    assert!(info.contains("    LogicSize: 1920, 1080\n"));
    assert!(info.contains("    Position: 0, 0\n"));

    let mut buf = Vec::new();
    write_outputs_json(&outputs, &mut buf).unwrap();
    let json = String::from_utf8(buf).unwrap();
    assert!(json.starts_with('['));
    assert!(json.contains("\"eDP-1\""));

    let toplevels = [ToplevelInfo {
        title: "Terminal".to_string(),
        app_id: "foot".to_string(),
        identifier: "id-1".to_string(),
    }];
    let mut buf = Vec::new();
    write_toplevels(&toplevels, &mut buf).unwrap();
    assert_eq!(
        String::from_utf8(buf).unwrap(),
        "app_id: \"foot\", title: \"Terminal\", identifier: \"id-1\"\n"
    );

    let mut buf = Vec::new();
    write_toplevels_json(&toplevels, &mut buf).unwrap();
    assert!(String::from_utf8(buf).unwrap().contains("\"id-1\""));
}
