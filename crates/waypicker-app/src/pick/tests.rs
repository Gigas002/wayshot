use waypicker_core::{Color, ColorOutput, PixelSource, Position};

use super::pick;
use crate::Error;

/// A screen of one color, remembering where it was read.
struct FakeSource {
    read: Vec<Position>,
    fail: bool,
}

impl PixelSource for FakeSource {
    type Error = Error;

    fn pixel(&mut self, point: Position) -> Result<Color, Error> {
        self.read.push(point);
        if self.fail {
            return Err(Error::Empty(point));
        }
        Ok(Color::from([0x12, 0x34, 0x56, 0xff]))
    }
}

#[test]
fn the_pixel_at_the_point_is_formatted() {
    let mut source = FakeSource {
        read: Vec::new(),
        fail: false,
    };
    let point = Position { x: 7, y: 9 };
    assert_eq!(
        pick(&mut source, point, ColorOutput::Hex).unwrap(),
        "#123456"
    );
    assert_eq!(source.read, vec![point]);
}

#[test]
fn a_source_failure_is_returned() {
    let mut source = FakeSource {
        read: Vec::new(),
        fail: true,
    };
    let err = pick(&mut source, Position { x: 1, y: 2 }, ColorOutput::Rgb).unwrap_err();
    assert!(matches!(err, Error::Empty(_)), "{err}");
}
