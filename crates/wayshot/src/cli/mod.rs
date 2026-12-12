//! Command-line argument definition using `clap`.

use std::path::PathBuf;

#[cfg(feature = "completions")]
use clap::ValueEnum;
use clap::{
    Parser,
    builder::{
        Styles,
        styling::{AnsiColor, Effects},
    },
};
#[cfg(feature = "logger")]
use tracing::Level;

use wayshot_core::encoding::EncodingFormat;

#[cfg(test)]
mod tests;

/// Shell variants for completion generation.
#[cfg(feature = "completions")]
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum Shell {
    Bash,
    Elvish,
    Fish,
    Pwsh,
    Zsh,
    Nushell,
}

fn get_styles() -> Styles {
    Styles::styled()
        .header(AnsiColor::Yellow.on_default() | Effects::BOLD)
        .usage(AnsiColor::Green.on_default() | Effects::BOLD)
        .literal(AnsiColor::Blue.on_default() | Effects::BOLD)
        .placeholder(AnsiColor::Green.on_default())
}

#[derive(Parser)]
#[command(version, about, styles = get_styles())]
pub(crate) struct Cli {
    // ─── Shell completions ────────────────────────────────────────────────────
    /// Generate shell completions and print to stdout.
    /// Example: wayshot --completions fish | source
    #[cfg(feature = "completions")]
    #[arg(long, value_name = "SHELL", exclusive = true, verbatim_doc_comment)]
    pub(crate) completions: Option<Shell>,

    // ─── Positional argument ──────────────────────────────────────────────────
    /// Custom screenshot file path. Accepts:
    ///   1. A directory — default naming scheme is applied.
    ///   2. A file path — encoding is inferred from the extension.
    ///
    /// To write the image to stdout, use --stdout.
    #[arg(value_name = "FILE", verbatim_doc_comment)]
    pub(crate) file: Option<PathBuf>,

    // ─── Query commands (print info then exit; no screenshot is taken) ────────
    /// List all connected outputs by name.
    #[arg(short, long, alias = "list-outputs")]
    pub(crate) list_outputs: bool,

    /// List all connected outputs with name, description, size and position in JSON format.
    #[arg(long)]
    pub(crate) list_outputs_json: bool,

    /// List all connected outputs with name, description, size, and position.
    #[arg(long)]
    pub(crate) list_outputs_info: bool,

    /// List all active toplevel windows. You will see the information about id+title+identifier.
    #[arg(long, alias = "list-windows")]
    pub(crate) list_toplevels: bool,

    /// List all active toplevel windows in JSON format.
    #[arg(long, alias = "list-windows-json")]
    pub(crate) list_toplevels_json: bool,

    // ─── Capture target (what to capture) ────────────────────────────────────
    /// Capture a fixed screen region given as a geometry string in slurp/grim
    /// format "x,y widthxheight". Coordinates may be negative.
    ///   Example: wayshot -G "$(slurp)" or wayshot -G "783,746 177x251"
    // `allow_hyphen_values` lets negative coordinates ("-1920,0 1920x1080") through.
    // The value is required, so this never swallows a following flag by accident.
    #[arg(
        short = 'G',
        long,
        value_name = "GEOMETRY",
        allow_hyphen_values = true,
        verbatim_doc_comment
    )]
    pub(crate) geometry_string: Option<String>,

    /// Capture a specific output/display by name.
    #[arg(short, long, conflicts_with = "geometry_string")]
    pub(crate) output: Option<String>,

    /// Interactively choose an output/display to capture.
    #[arg(long, alias = "choose-output", conflicts_with_all = ["geometry_string", "output"])]
    pub(crate) choose_output: bool,

    /// Capture a specific toplevel window by its identifier string.
    #[arg(long, alias = "window", conflicts_with_all = ["geometry_string", "output", "choose_output", "choose_toplevel"])]
    pub(crate) toplevel: Option<String>,

    /// Interactively choose a toplevel window to capture.
    #[arg(long, alias = "choose-window", conflicts_with_all = ["geometry_string", "output", "choose_output", "toplevel"])]
    pub(crate) choose_toplevel: bool,

    // ─── Capture options (how to capture) ────────────────────────────────────
    /// Include the cursor in the screenshot.
    #[arg(short, long)]
    pub(crate) cursor: bool,

    /// Wait this many milliseconds before taking the screenshot. No delay when unset.
    #[arg(long, value_name = "MS")]
    pub(crate) delay: Option<u32>,

    // ─── Output options (where/how to save the image) ─────────────────────────
    /// Image encoding format. Defaults to the FILE extension, then to `png`.
    #[arg(
        long,
        verbatim_doc_comment,
        visible_aliases = ["extension", "format", "file-format"],
        value_name = "FILE_EXTENSION",
        value_parser = encoding_parser()
    )]
    pub(crate) encoding: Option<EncodingFormat>,

    /// Write the encoded image to stdout. With FILE, both are written; without it, no file
    /// is saved. Outputs given on the command line replace the config's.
    #[arg(long, verbatim_doc_comment)]
    pub(crate) stdout: bool,

    /// `strftime`-style format for the output file name.
    /// Defaults to `wayshot-%Y_%m_%d-%H_%M_%S`.
    #[arg(long, verbatim_doc_comment)]
    pub(crate) file_name_format: Option<String>,

    // ─── Notification options ─────────────────────────────────────────────────
    /// Silents notification after screenshot.
    #[cfg(feature = "notifications")]
    #[arg(long, alias = "no-notifications")]
    pub(crate) silent: bool,

    // ─── Global options ───────────────────────────────────────────────────────
    /// Path to the config file. Defaults to:
    ///   1. `$XDG_CONFIG_HOME/wayshot/config.toml`
    ///   2. `$HOME/.config/wayshot/config.toml` when `$XDG_CONFIG_HOME` is unset
    ///   3. Built-in defaults when no file is found.
    ///
    /// A file that doesn't parse, or has an unknown key, is an error.
    #[arg(long, conflicts_with = "no_config", verbatim_doc_comment)]
    pub(crate) config: Option<PathBuf>,

    /// Ignore the default configuration file and use built-in defaults.
    #[arg(long, conflicts_with = "config")]
    pub(crate) no_config: bool,

    /// Log level written to stderr.
    #[cfg(feature = "logger")]
    #[arg(long)]
    pub(crate) log_level: Option<Level>,
}

/// `--encoding`'s values: the formats this build encodes, described in `--help`.
fn encoding_parser() -> impl clap::builder::TypedValueParser<Value = EncodingFormat> {
    use clap::builder::{PossibleValue, PossibleValuesParser, TypedValueParser};
    PossibleValuesParser::new(
        EncodingFormat::ALL
            .iter()
            .map(|&format| PossibleValue::new(format.as_str()).help(encoding_help(format))),
    )
    .try_map(|name| name.parse::<EncodingFormat>())
}

/// One line on `format` for `--help`.
fn encoding_help(format: EncodingFormat) -> &'static str {
    match format {
        #[cfg(feature = "jpeg")]
        EncodingFormat::Jpg => "JPG/JPEG encoder",
        EncodingFormat::Png => "PNG encoder (default)",
        #[cfg(feature = "pnm")]
        EncodingFormat::Ppm => "PPM encoder",
        #[cfg(feature = "qoi")]
        EncodingFormat::Qoi => "QOI encoder",
        #[cfg(feature = "webp")]
        EncodingFormat::Webp => "WebP encoder",
        #[cfg(feature = "avif")]
        EncodingFormat::Avif => "AVIF encoder. Requires the `avif` Cargo feature",
        #[cfg(any(feature = "jxl", feature = "jxl-libjxl"))]
        EncodingFormat::Jxl => {
            "JPEG-XL encoder. Requires the `jxl` (jxl-encoder) or `jxl-libjxl` (libjxl) Cargo feature"
        }
    }
}
