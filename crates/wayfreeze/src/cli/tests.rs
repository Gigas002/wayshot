use clap::{CommandFactory, Parser};

use super::Cli;

#[test]
fn the_command_line_is_consistent() {
    Cli::command().debug_assert();
}

#[test]
fn the_command_comes_after_a_double_dash_with_its_own_flags() {
    let cli = Cli::try_parse_from(["wayfreeze", "--", "wayshot", "-G", "--stdout"]).unwrap();
    assert_eq!(cli.command, ["wayshot", "-G", "--stdout"]);
    assert!(
        Cli::try_parse_from(["wayfreeze"])
            .unwrap()
            .command
            .is_empty()
    );
}

#[test]
fn a_command_without_the_double_dash_is_a_usage_error() {
    assert!(Cli::try_parse_from(["wayfreeze", "wayshot"]).is_err());
}
