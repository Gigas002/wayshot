//! `~` and environment variables in paths from the command line and the config.

#[cfg(test)]
mod tests;

/// `text` with a leading `~` (alone or before `/`) replaced by `$HOME`, and `$NAME` and
/// `${NAME}` by the variable's value, as `lookup` gives it. A `$` before anything else, and
/// `~user`, stay as they are.
///
/// # Errors
///
/// The name of the first variable `lookup` doesn't know (`HOME` for `~`).
pub(crate) fn expand(
    text: &str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let value = |name: &str| lookup(name).ok_or_else(|| name.to_owned());
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    if rest == "~" || rest.starts_with("~/") {
        out.push_str(&value("HOME")?);
        rest = &rest[1..];
    }
    while let Some(at) = rest.find('$') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let (name, next) = if let Some(braced) = after.strip_prefix('{') {
            match braced.find('}') {
                Some(end) if is_name(&braced[..end]) => (&braced[..end], &braced[end + 1..]),
                _ => ("", after),
            }
        } else {
            let end = after
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(after.len());
            (&after[..end], &after[end..])
        };
        if name.is_empty() {
            out.push('$');
        } else {
            out.push_str(&value(name)?);
        }
        rest = next;
    }
    out.push_str(rest);
    Ok(out)
}

/// Whether `name` is a variable name: ASCII letters, digits and `_`, not empty.
fn is_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
