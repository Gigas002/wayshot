use jiff::ZonedDateTime;

use super::{DEFAULT_FILE_NAME_FORMAT, file_name};
use crate::encoding::EncodingFormat;

fn noon() -> ZonedDateTime {
    "2026-11-18T10:00:05[UTC]".parse().unwrap()
}

#[test]
fn a_literal_format_is_the_name() {
    assert_eq!(
        file_name("literal-name", EncodingFormat::Png, &noon()).unwrap(),
        "literal-name.png"
    );
}

#[test]
fn the_default_format_names_the_time() {
    assert_eq!(
        file_name(DEFAULT_FILE_NAME_FORMAT, EncodingFormat::Png, &noon()).unwrap(),
        "wayshot-2026_11_18-10_00_05.png"
    );
}

#[test]
fn an_invalid_directive_names_the_format() {
    let err = file_name("shot-%K", EncodingFormat::Png, &noon()).unwrap_err();
    assert_eq!(err.format, "shot-%K");
    assert!(err.to_string().contains("shot-%K"), "{err}");
}
