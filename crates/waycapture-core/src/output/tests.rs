use super::*;
use crate::region::Region;

fn output(transform: Transform, physical: (u32, u32), logical: (u32, u32)) -> OutputInfo {
    OutputInfo {
        name: "DP-1".into(),
        description: "Dell U2720Q".into(),
        transform,
        scale: 2,
        physical_size: physical.into(),
        logical_region: LogicalRegion {
            inner: Region {
                position: Position { x: -1920, y: 0 },
                size: logical.into(),
            },
        },
    }
}

#[test]
fn an_output_shows_as_its_name_and_description() {
    let o = output(Transform::Normal, (3840, 2160), (1920, 1080));
    assert_eq!(o.to_string(), "DP-1 (Dell U2720Q)");
    assert_eq!(o.logical_position(), Position { x: -1920, y: 0 });
    assert_eq!(o.logical_size(), (1920, 1080).into());
    assert_eq!(o.physical_size(), (3840, 2160).into());
}

#[test]
fn the_pixel_scale_follows_the_mode_and_a_rotation() {
    assert_eq!(
        output(Transform::Normal, (3840, 2160), (1920, 1080)).pixel_scale(),
        2.0
    );
    assert_eq!(
        output(Transform::Normal, (2880, 1620), (1920, 1080)).pixel_scale(),
        1.5
    );
    // Rotated: the logical size is the mode's, turned.
    assert_eq!(
        output(Transform::Rotate90, (3840, 2160), (1080, 1920)).pixel_scale(),
        2.0
    );
}

/// A rotated output reports its mode unrotated (3840x2160) and its logical size rotated
/// (1080x1920 at scale 2). Comparing heights gave 2160/1920 = 1.125, so screenshots of a
/// portrait HiDPI monitor were cut to the top-left part of the screen.
#[test]
fn scale_of_rotated_outputs() {
    for transform in [
        Transform::Rotate90,
        Transform::Rotate270,
        Transform::Flipped90,
        Transform::Flipped270,
    ] {
        let output = output(transform, (3840, 2160), (1080, 1920));
        assert_eq!(output.pixel_scale(), 2.0, "{transform:?}");
    }
}
