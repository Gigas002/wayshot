//! The command line.

use clap::Parser;
use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
use waypicker_app::ColorOutput;

#[cfg(test)]
mod tests;

/// Print the color of the pixel at a point of a Wayland desktop.
///
/// The point comes from the argument or, without one, from stdin:
/// `waysip -p | waypicker -f hex`.
#[derive(Debug, Parser)]
#[command(version, about, long_about, verbatim_doc_comment)]
pub(crate) struct Cli {
    /// How to print the color.
    #[arg(short, long, value_name = "FORMAT", default_value = "plain", value_parser = format_parser())]
    pub(crate) format: ColorOutput,

    /// The point, `X,Y` in logical coordinates of the layout, or a slurp geometry
    /// `X,Y WxH` (its top-left corner). Read from stdin when not given.
    #[arg(value_name = "X,Y", verbatim_doc_comment)]
    pub(crate) point: Option<String>,
}

/// `--format`'s values, each described in `--help`.
fn format_parser() -> impl TypedValueParser<Value = ColorOutput> {
    PossibleValuesParser::new(
        ColorOutput::ALL
            .into_iter()
            .map(|format| PossibleValue::new(format.name()).help(format_help(format))),
    )
    .try_map(|name| name.parse::<ColorOutput>())
}

/// One line on `format` for `--help`.
fn format_help(format: ColorOutput) -> &'static str {
    match format {
        ColorOutput::Plain => "RGBA, float RGBA and hex, on three lines",
        ColorOutput::Hex => "#rrggbb",
        ColorOutput::HexAlpha => "#rrggbbaa",
        ColorOutput::Rgb => "rgb(r, g, b)",
        ColorOutput::Rgba => "rgba(r, g, b, a.aa)",
        ColorOutput::Hsl => "hsl(h, s%, l%)",
    }
}
