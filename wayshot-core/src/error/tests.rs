use super::*;

#[test]
fn error_messages_describe_what_failed() {
    assert_eq!(CoreError::NoOutputs.to_string(), "no outputs supplied");
    assert_eq!(
        CoreError::BufferTooSmall.to_string(),
        "image buffer is not big enough"
    );
    assert_eq!(
        CoreError::InvalidGeometry("bad".to_string()).to_string(),
        "invalid geometry: bad"
    );
}
