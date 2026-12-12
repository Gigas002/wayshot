//! One run: freeze, then the command or `ready` and stdin, then unfreeze.

use std::io::{self, Read, Write};
use std::process::ExitStatus;

use wayfreeze_app::{Error, Frozen, run_frozen};

use crate::cli::Cli;

#[cfg(test)]
mod tests;

/// Runs `cli`'s command frozen and returns its exit code; without one, freezes, prints
/// `ready` to `out` and stays frozen until `stdin` closes, then returns 0.
pub(crate) fn run(cli: &Cli, stdin: &mut impl Read, out: &mut impl Write) -> Result<u8, Error> {
    let Some((program, args)) = cli.command.split_first() else {
        let frozen = Frozen::connect()?;
        // A closed stdout or stdin only means nobody waits or holds the freeze.
        let _ = writeln!(out, "ready").and_then(|()| out.flush());
        let _ = io::copy(stdin, &mut io::sink());
        frozen.unfreeze()?;
        return Ok(0);
    };
    Ok(exit_code(run_frozen(program, args)?))
}

/// The command's exit code, or 128 + the signal that ended it, as shells report it.
pub(crate) fn exit_code(status: ExitStatus) -> u8 {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => u8::try_from(code).unwrap_or(1),
        (None, Some(signal)) => u8::try_from(128 + signal).unwrap_or(255),
        (None, None) => 1,
    }
}
