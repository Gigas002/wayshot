use super::*;

fn reply(pairs: &[(&str, Value<'_>)]) -> HashMap<String, OwnedValue> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.try_to_owned().unwrap()))
        .collect()
}

fn raw(width: u32, height: u32, stride: u32, format: u32) -> HashMap<String, OwnedValue> {
    reply(&[
        ("type", Value::from("raw")),
        ("width", Value::from(width)),
        ("height", Value::from(height)),
        ("stride", Value::from(stride)),
        ("format", Value::from(format)),
        ("scale", Value::from(2.0)),
    ])
}

#[test]
fn a_raw_reply_and_its_bytes_are_a_shot() {
    let shot = shot(&raw(2, 1, 8, 16), vec![1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
    assert_eq!(shot.format, PixelFormat::Xbgr8888);
    assert_eq!(
        shot.size,
        Size {
            width: 2,
            height: 1
        }
    );
    assert_eq!((shot.stride, shot.scale), (8, 2.0));
    let frame = shot.into_frame(LogicalRegion::default());
    assert_eq!(frame.transform, Transform::Normal);
    assert_eq!(frame.data.len(), 8);
}

#[test]
fn a_short_image_or_a_missing_value_is_named() {
    assert_eq!(
        shot(&raw(2, 2, 8, 16), vec![0; 10]),
        Err(Error::Short {
            got: 10,
            expected: 16
        })
    );
    let mut no_width = raw(2, 2, 8, 16);
    no_width.remove("width");
    assert_eq!(shot(&no_width, vec![0; 16]), Err(Error::Reply("width")));
    assert_eq!(shot(&raw(2, 2, 8, 13), vec![0; 16]), Err(Error::Format(13)));
}
