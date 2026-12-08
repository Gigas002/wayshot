use super::*;

fn report_of(selection_type: SelectionType, timestamps: &[u32]) -> String {
    let mut out = Vec::new();
    report(selection_type, timestamps, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

#[test]
fn too_few_frames_is_no_data() {
    assert_eq!(report_of(SelectionType::Point, &[]), "Bench err: no data\n");
    assert_eq!(
        report_of(SelectionType::Point, &[5]),
        "Bench err: no data\n"
    );
}

#[test]
fn a_click_reports_every_frame() {
    let out = report_of(SelectionType::Point, &[100, 116, 132, 150]);
    assert!(out.contains("avg fps       : 80.0"), "{out}");
    assert!(out.contains("min frametime : 16ms"), "{out}");
    assert!(out.contains("max frametime : 18ms"), "{out}");
    assert!(out.contains("latencies     : [16, 16, 18]"), "{out}");
}

#[test]
fn a_drag_is_trimmed_at_both_ends() {
    // 400 ms: 200 trimmed from each end leaves the frame at 200 alone.
    let out = report_of(SelectionType::Area, &[0, 100, 200, 300, 400]);
    assert!(out.starts_with("raw duration: 400ms\ntrimming 200ms from each end\n"));
    assert!(
        out.ends_with("bench err: not enough frames after trim\n"),
        "{out}"
    );
    let out = report_of(SelectionType::Area, &[0, 1000, 1016, 1032, 2000]);
    assert!(out.contains("latencies     : [1000, 16, 16, 968]"), "{out}");
}

/// Non-monotonic frame timestamps used to underflow and panic in `w[1] - w[0]`.
#[test]
fn non_monotonic_timestamps_do_not_panic() {
    let out = report_of(SelectionType::Point, &[100, 120, 110, 130]);
    assert!(out.contains("latencies     : [20, 0, 20]"), "{out}");
}
