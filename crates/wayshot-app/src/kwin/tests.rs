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
