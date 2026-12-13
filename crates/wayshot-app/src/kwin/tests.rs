use super::*;
use waycapture_core::{Position, Region, Size};

fn output(x: i32, y: i32, width: u32, height: u32) -> OutputInfo {
    OutputInfo {
        logical_region: LogicalRegion {
            inner: Region {
                position: Position { x, y },
                size: Size { width, height },
            },
        },
        ..OutputInfo::default()
    }
}

#[test]
fn the_workspace_is_every_output_s_bounds() {
    let outputs = [output(0, 100, 1280, 720), output(1280, 0, 640, 360)];
    assert_eq!(
        bounds(&outputs).unwrap().inner,
        Region {
            position: Position { x: 0, y: 0 },
            size: Size {
                width: 1920,
                height: 820
            }
        }
    );
    assert!(bounds(&[]).is_err());
}

fn region(x: i32, y: i32, width: u32, height: u32) -> LogicalRegion {
    output(x, y, width, height).logical_region
}

/// Regression: on KWin a region partly or wholly off the outputs came back padded with
/// transparent pixels, or as a transparent image, where the Wayland path clips or fails.
#[test]
fn regions_are_clipped_to_the_outputs_and_fail_on_none() {
    let outputs = [output(0, 0, 1920, 1080), output(1920, 0, 1280, 720)];
    assert_eq!(
        clip(region(100, 200, 640, 360), &outputs).unwrap(),
        region(100, 200, 640, 360)
    );
    assert_eq!(
        clip(region(1800, 1000, 400, 400), &outputs).unwrap(),
        region(1800, 1000, 400, 80)
    );
    assert_eq!(
        clip(region(-50, -50, 100, 100), &outputs).unwrap(),
        region(0, 0, 50, 50)
    );
    let off = clip(region(5000, 5000, 100, 100), &outputs).unwrap_err();
    assert_eq!(
        off.to_string(),
        "the region (5000, 5000) (100x100) is on no output",
        "the Wayland path's error"
    );
    // Inside the bounding box but in the gap below the smaller output.
    assert!(clip(region(2000, 800, 100, 100), &outputs).is_err());
}
