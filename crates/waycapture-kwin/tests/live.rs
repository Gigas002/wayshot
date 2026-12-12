//! KWin's ScreenShot2 on a private headless KWin.

use waycapture_core::{Position, Region, Size};
use waycapture_kwin::testing::OUTPUT;
use waycapture_kwin::{KWin, Target, kwin_or_skip};

#[test]
fn a_screen_comes_whole_at_its_size() {
    let kwin = kwin_or_skip!();
    let client = KWin::with_connection(kwin.connect_bus());
    let shot = client
        .capture(&Target::Screen(OUTPUT.0.to_string()), false)
        .unwrap();
    assert_eq!(
        shot.size,
        Size {
            width: OUTPUT.1,
            height: OUTPUT.2
        }
    );
    assert!(shot.data.len() >= shot.stride * OUTPUT.2 as usize);
}

#[test]
fn an_area_and_the_workspace_come_at_their_sizes() {
    let kwin = kwin_or_skip!();
    let client = KWin::with_connection(kwin.connect_bus());
    let area = Region {
        position: Position { x: 10, y: 20 },
        size: Size {
            width: 100,
            height: 50,
        },
    };
    let shot = client.capture(&Target::Area(area), true).unwrap();
    assert_eq!(shot.size, area.size);
    let shot = client.capture(&Target::Workspace, false).unwrap();
    assert_eq!((shot.size.width, shot.size.height), (OUTPUT.1, OUTPUT.2));
}

#[test]
fn an_unknown_screen_is_kwin_s_error() {
    let kwin = kwin_or_skip!();
    let client = KWin::with_connection(kwin.connect_bus());
    let err = client
        .capture(&Target::Screen("NOPE-9".to_string()), false)
        .unwrap_err();
    assert!(
        matches!(&err, waycapture_kwin::Error::Call { method: "CaptureScreen", error } if error.contains("InvalidScreen")),
        "{err}"
    );
}
