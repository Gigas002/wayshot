use clap::{CommandFactory, Parser};
use waypicker_app::ColorOutput;

use super::Cli;

#[test]
fn the_command_line_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn format_defaults_to_plain_and_takes_every_name() {
    let cli = Cli::try_parse_from(["waypicker"]).unwrap();
    assert_eq!(cli.format, ColorOutput::Plain);
    assert_eq!(cli.point, None);
    for format in ColorOutput::ALL {
        let cli = Cli::try_parse_from(["waypicker", "-f", format.name(), "1,2"]).unwrap();
        assert_eq!(cli.format, format);
        assert_eq!(cli.point.as_deref(), Some("1,2"));
    }
}

#[test]
fn an_unknown_format_is_a_usage_error() {
    let err = Cli::try_parse_from(["waypicker", "--format", "cmyk"]).unwrap_err();
    assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
}
