//! `--completions SHELL`: the shell completion script, on stdout.

use std::io::Write;

use clap::{CommandFactory, ValueEnum};
use clap_complete::generate;

use crate::cli::Cli;

#[cfg(test)]
mod tests;

/// The shells completions are made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Shell {
    /// Bash.
    Bash,
    /// Elvish.
    Elvish,
    /// Fish.
    Fish,
    /// PowerShell.
    Pwsh,
    /// Zsh.
    Zsh,
    /// Nushell.
    Nushell,
}

/// Writes `shell`'s completion script for waysip to `out`.
pub(crate) fn write(shell: Shell, out: &mut dyn Write) {
    let mut cmd = Cli::command();
    match shell {
        Shell::Bash => generate(clap_complete::shells::Bash, &mut cmd, "waysip", out),
        Shell::Elvish => generate(clap_complete::shells::Elvish, &mut cmd, "waysip", out),
        Shell::Fish => generate(clap_complete::shells::Fish, &mut cmd, "waysip", out),
        Shell::Pwsh => generate(clap_complete::shells::PowerShell, &mut cmd, "waysip", out),
        Shell::Zsh => generate(clap_complete::shells::Zsh, &mut cmd, "waysip", out),
        Shell::Nushell => generate(clap_complete_nushell::Nushell, &mut cmd, "waysip", out),
    }
}
