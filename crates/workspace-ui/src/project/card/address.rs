//! The address of a repository, as the owner types it. Macus checks it again
//! and gives the project its name.

/// As much as Macus takes.
const MOST: usize = 255;

/// Why this is no address that Macus could take. None of these has the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    Empty,
    /// It is a link, or can be a part of one. It can have a password in it.
    Link,
    Characters,
    /// It does not have an owner and a name.
    Parts,
}

/// Such as `acme/shop`, or with a host in front.
pub(super) fn read(text: &str) -> Result<&str, Problem> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Problem::Empty);
    }
    // No address has any of these. A scheme, a user, a password, a port, a
    // query, a fragment and an encoded character need one of them.
    let link = |c| matches!(c, ':' | '@' | '?' | '#' | '&' | '=' | '%' | '\\');
    if text.len() > MOST || text.contains(link) || text.contains("//") {
        return Err(Problem::Link);
    }
    let taken = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
    if !text.chars().all(taken) {
        return Err(Problem::Characters);
    }
    let parts: Vec<_> = text.split('/').collect();
    let (host, path) = match parts.split_first() {
        Some((host, path)) if host.contains('.') => (Some(*host), path),
        _ => (None, &parts[..]),
    };
    let has_name = host.is_none_or(|host| host.split('.').all(|label| !label.is_empty()));
    let last = path.last().copied().unwrap_or_default();
    let whole = path.len() >= 2
        && path.iter().all(|part| !matches!(*part, "" | "." | ".."))
        && !last.eq_ignore_ascii_case(".git");
    match has_name && whole {
        true => Ok(text),
        false => Err(Problem::Parts),
    }
}

/// Whether both name the same repository. Macus reads them like this.
pub(super) fn same(one: &str, other: &str) -> bool {
    let plain = |text: &str| {
        let text = text.trim().to_ascii_lowercase();
        let text = text.strip_suffix(".git").unwrap_or(&text);
        text.strip_prefix("github.com/").unwrap_or(text).to_owned()
    };
    plain(one) == plain(other)
}
