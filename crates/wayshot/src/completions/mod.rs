//! Shell completion script generation (`--completions`).

use std::io::Write;

use clap::CommandFactory;
use clap_complete::generate;

use crate::cli::{Cli, Shell};

#[cfg(test)]
mod tests;

/// Writes a shell completion script for `shell` into `out`.
pub(crate) fn write_completions(shell: Shell, out: &mut impl Write) {
    let mut cmd = Cli::command();
    match shell {
        Shell::Bash => generate(clap_complete::shells::Bash, &mut cmd, "wayshot", out),
        Shell::Elvish => generate(clap_complete::shells::Elvish, &mut cmd, "wayshot", out),
        Shell::Fish => generate(clap_complete::shells::Fish, &mut cmd, "wayshot", out),
        Shell::Pwsh => generate(clap_complete::shells::PowerShell, &mut cmd, "wayshot", out),
        Shell::Zsh => generate(clap_complete::shells::Zsh, &mut cmd, "wayshot", out),
        Shell::Nushell => generate(clap_complete_nushell::Nushell, &mut cmd, "wayshot", out),
    }
}
