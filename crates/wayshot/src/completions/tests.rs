use super::write_completions;
use crate::cli::Shell;

#[test]
fn write_completions_produces_nonempty_output_for_every_shell() {
    for shell in [
        Shell::Bash,
        Shell::Elvish,
        Shell::Fish,
        Shell::Pwsh,
        Shell::Zsh,
        Shell::Nushell,
    ] {
        let mut buf = Vec::new();
        write_completions(shell, &mut buf);
        let text = String::from_utf8(buf).expect("completions are valid UTF-8");
        assert!(
            text.contains("wayshot"),
            "missing binary name for {shell:?}"
        );
    }
}
