use super::expand;

fn env(name: &str) -> Option<String> {
    match name {
        "HOME" => Some("/home/me".into()),
        "PICS" => Some("/data/pics".into()),
        "EMPTY" => Some(String::new()),
        _ => None,
    }
}

#[test]
fn a_leading_tilde_is_home() {
    assert_eq!(expand("~", env).unwrap(), "/home/me");
    assert_eq!(expand("~/shots", env).unwrap(), "/home/me/shots");
}

#[test]
fn a_tilde_elsewhere_or_before_a_user_stays() {
    assert_eq!(expand("~user/x", env).unwrap(), "~user/x");
    assert_eq!(expand("a/~/b", env).unwrap(), "a/~/b");
}

#[test]
fn variables_bare_and_braced_are_their_values() {
    assert_eq!(expand("$PICS/a.png", env).unwrap(), "/data/pics/a.png");
    assert_eq!(
        expand("${PICS}x/$HOME", env).unwrap(),
        "/data/picsx//home/me"
    );
    assert_eq!(expand("a${EMPTY}b", env).unwrap(), "ab");
}

#[test]
fn a_dollar_naming_no_variable_stays() {
    assert_eq!(expand("cost$ 5$", env).unwrap(), "cost$ 5$");
    assert_eq!(expand("${not closed", env).unwrap(), "${not closed");
    assert_eq!(expand("${a-b}", env).unwrap(), "${a-b}");
}

#[test]
fn an_unset_variable_is_named() {
    assert_eq!(expand("$NOPE/x", env), Err("NOPE".into()));
    assert_eq!(expand("${NOPE}", env), Err("NOPE".into()));
    assert_eq!(expand("~/x", |_| None), Err("HOME".into()));
}
