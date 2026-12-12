//! One run: the point from the argument or stdin, its color, printed.

use std::io::{BufRead, Write};

use waypicker_app::{PixelSource, parse_point, pick};

use crate::cli::Cli;
use crate::error::RunError;

#[cfg(test)]
mod tests;

/// Standard input, and whether a person types it.
pub(crate) struct Stdin<R> {
    /// A terminal: no point is waiting there.
    pub(crate) terminal: bool,
    /// What it reads.
    pub(crate) reader: R,
}

/// Prints the color at the point `cli` or `stdin` gives, from the source `connect` opens.
/// The point is checked before connecting.
pub(crate) fn run<S, R>(
    cli: &Cli,
    mut stdin: Stdin<R>,
    connect: impl FnOnce() -> Result<S, waypicker_app::Error>,
    out: &mut impl Write,
) -> Result<(), RunError>
where
    S: PixelSource,
    waypicker_app::Error: From<S::Error>,
    R: BufRead,
{
    let text = match &cli.point {
        Some(point) => point.clone(),
        None if stdin.terminal => {
            return Err(RunError::Usage(
                "no point: give X,Y, or pipe one in (waysip -p | waypicker)".to_string(),
            ));
        }
        None => {
            let mut line = String::new();
            stdin.reader.read_line(&mut line)?;
            line
        }
    };
    let point = parse_point(&text).map_err(|e| RunError::Usage(e.to_string()))?;
    let color = pick(&mut connect()?, point, cli.format)?;
    writeln!(out, "{color}")?;
    out.flush()?;
    Ok(())
}
