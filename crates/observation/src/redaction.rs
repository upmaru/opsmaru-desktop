//! Hides values that look like secrets in a command line or working directory.
//! Best effort: it misses unusual forms and sometimes hides something
//! harmless. Nothing here says that what remains is safe to show elsewhere.
//!
//! The rules are decision 6 of `add-macus-instance-detail`. Every search moves
//! forward only, so the work grows with the length of the text and no more.

use crate::instances::hidden;
use std::{fmt, ops::Range};

/// The same for every value, so it gives away neither length nor content.
const MASK: &str = "••••••";
const SPOKEN: &str = "hidden value";

/// Text with recognized secrets masked. It can still hold others, so its
/// debug output shows nothing.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Masked {
    text: String,
    spoken: String,
    hides: bool,
}

impl Masked {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The same text for assistive technology.
    pub fn spoken(&self) -> &str {
        &self.spoken
    }

    /// Whether anything is masked.
    pub fn hides(&self) -> bool {
        self.hides
    }

    fn push(&mut self, text: &str) {
        self.text.push_str(text);
        self.spoken.push_str(text);
    }

    fn mask(&mut self) {
        self.text.push_str(MASK);
        self.spoken.push_str(SPOKEN);
        self.hides = true;
    }
}

impl fmt::Debug for Masked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Masked(..)")
    }
}

/// A command line. `cut` says that the last argument may be incomplete.
pub(crate) fn command(arguments: &[String], cut: bool) -> Masked {
    let arguments: Vec<_> = arguments.iter().map(|a| clean(a)).collect();
    let ranges = secrets(&arguments, cut);
    let shown = arguments
        .iter()
        .zip(&ranges)
        .rposition(|(argument, ranges)| !argument.is_empty() || !ranges.is_empty())
        .map_or(0, |last| last + 1);
    let mut line = Masked::default();
    for (index, argument) in arguments[..shown].iter().enumerate() {
        if index > 0 {
            line.push(" ");
        }
        // Quotes must not tell that a hidden value has a space.
        let mut visible = 0;
        let mut spaced = false;
        for range in &ranges[index] {
            spaced |= has_space(&argument[visible..range.start]);
            visible = range.end;
        }
        spaced |= has_space(&argument[visible..]);
        let quoted = spaced || (argument.is_empty() && ranges[index].is_empty());
        if quoted {
            line.push("\"");
        }
        write(&mut line, argument, &ranges[index]);
        if quoted {
            line.push("\"");
        }
    }
    line
}

/// A working directory, by the same rules.
pub(crate) fn directory(path: &str) -> Masked {
    let path = [clean(path)];
    let ranges = secrets(&path, false);
    let mut shown = Masked::default();
    write(&mut shown, &path[0], &ranges[0]);
    shown
}

/// Lines of a log, by the same rules, for text that the owner may share.
pub fn redact(lines: &[String]) -> Vec<String> {
    let lines: Vec<_> = lines.iter().map(|line| clean(line)).collect();
    let hide = |(line, ranges): (&String, &Vec<_>)| {
        let mut shown = Masked::default();
        write(&mut shown, line, ranges);
        shown.text
    };
    lines
        .iter()
        .zip(&secrets(&lines, false))
        .map(hide)
        .collect()
}

/// The whole command line, for the owner who asked to see it.
pub(crate) fn full_command(arguments: &[String]) -> String {
    let mut arguments: Vec<_> = arguments.iter().map(|a| clean(a)).collect();
    while arguments.last().is_some_and(String::is_empty) {
        arguments.pop();
    }
    for argument in &mut arguments {
        if argument.is_empty() || has_space(argument) {
            *argument = format!("\"{argument}\"");
        }
    }
    arguments.join(" ")
}

/// One line without control or invisible characters, which could otherwise
/// split a name or reorder the text.
pub(crate) fn clean(text: &str) -> String {
    text.chars()
        .filter_map(|c| match c {
            '\t'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => Some(' '),
            c => (!hidden(c)).then_some(c),
        })
        .collect()
}

fn write(out: &mut Masked, text: &str, ranges: &[Range<usize>]) {
    let mut shown = 0;
    for range in ranges {
        out.push(&text[shown..range.start]);
        out.mask();
        shown = range.end;
    }
    out.push(&text[shown..]);
}

fn has_space(text: &str) -> bool {
    text.contains(char::is_whitespace)
}

/// What an argument says about the next one.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    Nothing,
    /// The value of an option or the word after `Bearer`.
    Value,
    /// The value of a header. A scheme such as `Basic` is only its first word.
    Header,
    /// The password option of a known program. Its value can be anything.
    Password,
}

/// The ranges to hide in each argument, in order and without overlaps.
fn secrets(arguments: &[String], cut: bool) -> Vec<Vec<Range<usize>>> {
    let mut found: Vec<Vec<Range<usize>>> = vec![Vec::new(); arguments.len()];
    let program = arguments.first().map_or(Program::Other, |a| program(a));
    let mut used = false;
    let mut next = Next::Nothing;
    for (index, argument) in arguments.iter().enumerate() {
        let given = std::mem::replace(&mut next, Next::Nothing);
        if given == Next::Password || (given != Next::Nothing && !argument.starts_with("--")) {
            found[index].push(0..argument.len());
            if given == Next::Header && scheme(argument) {
                next = Next::Value;
            }
            continue;
        }
        let end = cut && index + 1 == arguments.len();
        let hide = &mut found[index];
        if option(argument) == argument.len()
            && let Some(value) = arguments.get(index + 1)
            && takes_secret(argument, value)
        {
            next = Next::Value;
        }
        if let Some(after) = assignments(argument, hide) {
            next = after;
        }
        if has_space(argument) {
            options(argument, hide);
        }
        if bearer(argument, hide) {
            next = Next::Value;
        }
        addresses(argument, end, hide);
        web_tokens(argument, end, hide);
        known_tokens(argument, end, hide);
        if index > 0 {
            match program {
                Program::Sshpass if !used && argument.starts_with("-p") => {
                    used = true;
                    if argument.len() == 2 {
                        next = Next::Password;
                    } else {
                        hide.push(2..argument.len());
                    }
                }
                Program::Mysql if argument.starts_with("-p") && argument.len() > 2 => {
                    hide.push(2..argument.len());
                }
                Program::Redis if argument == "-a" => next = Next::Password,
                Program::Curl => {
                    if ["-u", "-U", "--user", "--proxy-user"].contains(&argument.as_str()) {
                        if let Some(value) = arguments.get(index + 1)
                            && let Some(at) = value.find(':')
                        {
                            found[index + 1].push(at + 1..value.len());
                        }
                    } else if ["-u", "-U", "--user=", "--proxy-user="]
                        .iter()
                        .any(|name| argument.starts_with(name))
                        && let Some(at) = argument.find(':')
                    {
                        hide.push(at + 1..argument.len());
                    }
                }
                _ => {}
            }
        }
    }
    key_blocks(arguments, &mut found);
    for ranges in &mut found {
        ranges.sort_by_key(|range| (range.start, range.end));
        ranges.dedup_by(|next, kept| {
            let joined = next.start <= kept.end;
            if joined {
                kept.end = kept.end.max(next.end);
            }
            joined
        });
    }
    found
}

/// Programs whose short options take a password.
#[derive(Clone, Copy)]
enum Program {
    Sshpass,
    Mysql,
    Redis,
    Curl,
    Other,
}

fn program(path: &str) -> Program {
    match path.rsplit('/').next().unwrap_or_default() {
        "sshpass" => Program::Sshpass,
        "mysql" | "mysqldump" | "mysqladmin" | "mariadb" | "mariadb-dump" | "mariadb-admin" => {
            Program::Mysql
        }
        "redis-cli" => Program::Redis,
        "curl" => Program::Curl,
        _ => Program::Other,
    }
}

const SECRET_ENDINGS: [&str; 20] = [
    "password",
    "passwords",
    "passwd",
    "passwds",
    "passphrase",
    "passphrases",
    "secret",
    "secrets",
    "token",
    "tokens",
    "credential",
    "credentials",
    "apikey",
    "privatekey",
    "secretkey",
    "accesskey",
    "storepass",
    "keypass",
    "requirepass",
    "masterauth",
];
const SECRET_LAST: [&str; 7] = [
    "pass",
    "pwd",
    "auth",
    "authorization",
    "cookie",
    "sig",
    "signature",
];
const BEFORE_KEY: [&str; 10] = [
    "api",
    "secret",
    "private",
    "access",
    "auth",
    "signing",
    "encryption",
    "master",
    "account",
    "shared",
];
/// A name that ends so is about a secret but does not hold one.
const DESCRIBES: [&str; 16] = [
    "file", "path", "dir", "url", "uri", "endpoint", "name", "type", "count", "limit", "length",
    "size", "ttl", "expiry", "timeout", "stdin",
];

/// Whether a value with this name is probably a secret.
fn suggests_secret(name: &str, value: &str) -> bool {
    let words = words(name);
    let Some(last) = words.last() else {
        return false;
    };
    let ends = |word: &String, with: &[&str]| with.iter().any(|end| word.ends_with(end));
    if DESCRIBES.contains(&last.as_str()) {
        return false;
    }
    // `PWD` alone is also the working directory, which is absolute.
    if words.len() == 1 && last == "pwd" && value.starts_with('/') {
        return false;
    }
    // A count, as in `--max-tokens 4096`.
    if words.iter().any(|word| word.ends_with("tokens"))
        && !value.is_empty()
        && value.bytes().all(|b| b.is_ascii_digit())
    {
        return false;
    }
    SECRET_LAST.contains(&last.as_str())
        || words.iter().any(|word| ends(word, &SECRET_ENDINGS))
        || words
            .windows(2)
            .any(|pair| pair[1] == "key" && ends(&pair[0], &BEFORE_KEY))
}

/// Split a name at punctuation, digits and a change to upper case.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut lower = false;
    for c in name.chars() {
        if !c.is_ascii_alphabetic() || (lower && c.is_ascii_uppercase()) {
            words.push(String::new());
        }
        if c.is_ascii_alphabetic() {
            let word = words.last_mut().expect("starts with one word");
            word.push(c.to_ascii_lowercase());
        }
        lower = c.is_ascii_lowercase();
    }
    words.retain(|word| !word.is_empty());
    words
}

fn in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')
}

/// The length of the option name that starts the text, or 0.
fn option(text: &str) -> usize {
    let name = text.strip_prefix('-').unwrap_or_default();
    let name = name.strip_prefix('-').unwrap_or(name);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return 0;
    }
    text.find(|c| !in_name(c)).unwrap_or(text.len())
}

fn takes_secret(option: &str, value: &str) -> bool {
    !option.trim_start_matches('-').starts_with("no-") && suggests_secret(option, value)
}

/// The first word of an `Authorization` value.
fn scheme(word: &str) -> bool {
    ["bearer", "basic", "digest", "token"]
        .iter()
        .any(|scheme| word.eq_ignore_ascii_case(scheme))
}

/// Finds the next match at or after a position. Positions only grow, so all
/// searches together read the text once.
struct Ahead<'a> {
    text: &'a str,
    stops: fn(&str, usize, char) -> bool,
    found: Option<usize>,
}

impl<'a> Ahead<'a> {
    fn new(text: &'a str, stops: fn(&str, usize, char) -> bool) -> Self {
        Self {
            text,
            stops,
            found: None,
        }
    }

    /// The end of the text if there is none.
    fn from(&mut self, position: usize) -> usize {
        if self.found.is_none_or(|found| found < position) {
            let rest = self.text[position..].char_indices();
            self.found = Some(
                rest.map(|(at, c)| (position + at, c))
                    .find(|(at, c)| (self.stops)(self.text, *at, *c))
                    .map_or(self.text.len(), |(at, _)| at),
            );
        }
        self.found.unwrap_or(self.text.len())
    }
}

/// How a value is quoted. A quote inside JSON inside a string is escaped.
#[derive(Clone, Copy)]
enum Quote {
    Double,
    Single,
    EscapedDouble,
    EscapedSingle,
}

impl Quote {
    fn starting(text: &str) -> Option<Self> {
        Some(match text.as_bytes() {
            [b'"', ..] => Self::Double,
            [b'\'', ..] => Self::Single,
            [b'\\', b'"', ..] => Self::EscapedDouble,
            [b'\\', b'\'', ..] => Self::EscapedSingle,
            _ => return None,
        })
    }

    fn ending(text: &str) -> Option<Self> {
        Some(match text.as_bytes() {
            [.., b'\\', b'"'] => Self::EscapedDouble,
            [.., b'\\', b'\''] => Self::EscapedSingle,
            [.., b'"'] => Self::Double,
            [.., b'\''] => Self::Single,
            _ => return None,
        })
    }

    fn len(self) -> usize {
        match self {
            Self::Double | Self::Single => 1,
            Self::EscapedDouble | Self::EscapedSingle => 2,
        }
    }
}

/// Where the values in one text end.
struct Ends<'a> {
    text: &'a str,
    word: Ahead<'a>,
    quotes: [Ahead<'a>; 4],
}

impl<'a> Ends<'a> {
    fn new(text: &'a str) -> Self {
        fn escaped(text: &str, at: usize) -> bool {
            text[..at].ends_with('\\')
        }
        Self {
            text,
            word: Ahead::new(text, |_, _, c| {
                c.is_whitespace() || matches!(c, '&' | ';' | '"' | '\'')
            }),
            quotes: [
                Ahead::new(text, |text, at, c| c == '"' && !escaped(text, at)),
                // A shell does not escape inside single quotes.
                Ahead::new(text, |_, _, c| c == '\''),
                Ahead::new(text, |text, at, _| {
                    text[at..].starts_with("\\\"") && !escaped(text, at)
                }),
                Ahead::new(text, |text, at, _| {
                    text[at..].starts_with("\\'") && !escaped(text, at)
                }),
            ],
        }
    }

    fn quote(&mut self, quote: Quote, from: usize) -> usize {
        self.quotes[quote as usize].from(from)
    }

    /// The value that starts here: what its quotes hold, or one word.
    fn value(&mut self, start: usize) -> Range<usize> {
        match Quote::starting(&self.text[start..]) {
            Some(quote) => {
                let start = start + quote.len();
                start..self.quote(quote, start)
            }
            None => {
                let mut end = self.word.from(start);
                // Never leave half of an escaped quote.
                if end > start && self.text[..end].ends_with('\\') && end < self.text.len() {
                    end -= 1;
                }
                start..end
            }
        }
    }
}

fn after_spaces(text: &str, from: usize) -> usize {
    text.len() - text[from..].trim_start().len()
}

/// `NAME=value` and `NAME: value`, anywhere in the argument. Gives what the
/// next argument holds if a header's value is not in this one.
fn assignments(text: &str, hide: &mut Vec<Range<usize>>) -> Option<Next> {
    let mut ends = Ends::new(text);
    let mut next = None;
    for (at, separator) in text.char_indices().filter(|(_, c)| matches!(c, '=' | ':')) {
        if separator == ':' && text[at + 1..].starts_with("//") {
            continue;
        }
        let before = text[..at].trim_end();
        let closed = Quote::ending(before).map_or(0, Quote::len);
        let before = &before[..before.len() - closed];
        let start = before.rfind(|c| !in_name(c)).map_or(0, |other| {
            other + before[other..].chars().next().map_or(0, char::len_utf8)
        });
        let name = &before[start..];
        let value = after_spaces(text, at + 1);
        let rest = start == 0 || text[..start].ends_with('=');
        // The quote that opens before the name also ends the value.
        let opened = Quote::ending(&text[..start]).filter(|_| closed == 0);
        let range = if rest {
            value..text.len()
        } else if let Some(quote) = opened {
            value..ends.quote(quote, value)
        } else {
            ends.value(value)
        };
        let unquoted = Quote::starting(&text[value..]).map_or(value, |quote| value + quote.len());
        let given = &text[unquoted.min(range.end)..range.end];
        if name.is_empty() || !suggests_secret(name, given) {
            continue;
        }
        if separator == ':' {
            if value == text.len() {
                next = Some(Next::Header);
                continue;
            }
            if scheme(&text[range.clone()]) {
                if range.end == text.len() {
                    next = Some(Next::Value);
                } else {
                    let word = after_spaces(text, range.end);
                    hide.push(ends.value(word));
                }
            }
        }
        hide.push(range);
    }
    next
}

/// Options and their values inside one argument, as in a script for `sh -c`.
fn options(text: &str, hide: &mut Vec<Range<usize>>) {
    let mut ends = Ends::new(text);
    let mut start = true;
    for (at, c) in text.char_indices() {
        if c == '-' && start {
            let end = at + option(&text[at..]);
            let value = after_spaces(text, end);
            if end > at && value > end && value < text.len() && !text[value..].starts_with("--") {
                let range = ends.value(value);
                if takes_secret(&text[at..end], &text[range.clone()]) {
                    hide.push(range);
                }
            }
        }
        start = c.is_whitespace();
    }
}

/// Whether a token can start here, and not in the middle of a word.
fn starts_word(text: &str, at: usize) -> bool {
    !text[..at].ends_with(|c: char| c.is_ascii_alphanumeric())
}

/// The word after `Bearer`. True if it is in the next argument.
fn bearer(text: &str, hide: &mut Vec<Range<usize>>) -> bool {
    const WORD: &str = "bearer";
    let mut ends = Ends::new(text);
    for (at, _) in text.char_indices() {
        let end = at + WORD.len();
        if !text
            .get(at..end)
            .is_some_and(|word| word.eq_ignore_ascii_case(WORD))
            || !starts_word(text, at)
        {
            continue;
        }
        let value = after_spaces(text, end);
        if value == text.len() {
            return true;
        }
        if value > end {
            hide.push(ends.value(value));
        }
    }
    false
}

/// Passwords in `scheme://user:password@host`. Web addresses also carry
/// tokens as the user.
fn addresses(text: &str, cut: bool, hide: &mut Vec<Range<usize>>) {
    for (at, separator) in text.match_indices("://") {
        let start = at + separator.len();
        let end = text[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '/' | '?' | '#' | '"' | '\''))
            .map_or(text.len(), |end| start + end);
        let authority = &text[start..end];
        let scheme = &text[text[..at]
            .rfind(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '+' | '.' | '-'))
            .map_or(0, |other| {
                other + text[other..].chars().next().map_or(0, char::len_utf8)
            })..at];
        match authority.rfind('@') {
            Some(user) => {
                let last = scheme.rsplit('+').next().unwrap_or_default();
                if ["http", "https"]
                    .iter()
                    .any(|web| last.eq_ignore_ascii_case(web))
                {
                    hide.push(start..start + user);
                } else if let Some(password) = authority[..user].find(':') {
                    hide.push(start + password + 1..start + user);
                }
            }
            // The rest, with the host, was cut off.
            None if cut && end == text.len() => hide.push(start..end),
            None => {}
        }
    }
}

/// JSON web tokens.
fn web_tokens(text: &str, cut: bool, hide: &mut Vec<Range<usize>>) {
    let mut from = 0;
    for (at, _) in text.match_indices("eyJ") {
        if at < from || !starts_word(text, at) {
            continue;
        }
        from = text[at..]
            .find(|c| !in_name(c))
            .map_or(text.len(), |end| at + end);
        if text[at..from].contains('.') || (cut && from == text.len()) {
            hide.push(at..from);
        }
    }
}

const PREFIXES: [&str; 28] = [
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "xoxr-",
    "xoxs-",
    "xapp-",
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "rk_test_",
    "AIza",
    "npm_",
    "pypi-",
    "hf_",
    "dckr_pat_",
    "hvs.",
    "hvb.",
    "SG.",
    "whsec_",
    "AGE-SECRET-KEY-1",
];

/// Tokens that well-known services mark with a prefix.
fn known_tokens(text: &str, cut: bool, hide: &mut Vec<Range<usize>>) {
    let mut from = 0;
    for (at, _) in text.char_indices() {
        if at < from || !starts_word(text, at) {
            continue;
        }
        let Some(prefix) = PREFIXES.iter().find(|p| text[at..].starts_with(**p)) else {
            continue;
        };
        from = text[at..]
            .find(|c| !in_name(c))
            .map_or(text.len(), |end| at + end);
        let body = &text[at + prefix.len()..from];
        if (body.len() >= 16 && body.contains(|c: char| c.is_ascii_digit()))
            || (cut && from == text.len())
        {
            hide.push(at..from);
        }
    }
}

/// Private key blocks, which an unquoted command spreads over arguments.
fn key_blocks(arguments: &[String], found: &mut [Vec<Range<usize>>]) {
    let text = arguments.join(" ");
    let mut from = 0;
    let mut offset = 0;
    let mut index = 0;
    while let Some(start) = key_line(&text, "-----BEGIN ", from) {
        let end = key_line(&text, "-----END ", start.end).map_or(text.len(), |line| line.end);
        // Both the blocks and the arguments are in order.
        while index < arguments.len() && offset < end {
            let argument = offset..offset + arguments[index].len();
            let shared = argument.start.max(start.start)..argument.end.min(end);
            if shared.start < shared.end {
                found[index].push(shared.start - offset..shared.end - offset);
            }
            if argument.end >= end {
                break;
            }
            offset = argument.end + 1;
            index += 1;
        }
        from = end;
    }
}

/// The next line such as `-----BEGIN RSA PRIVATE KEY-----`.
fn key_line(text: &str, opening: &str, from: usize) -> Option<Range<usize>> {
    text[from..].match_indices(opening).find_map(|(at, _)| {
        let start = from + at;
        let label = &text[start + opening.len()..];
        let end = label
            .find(|c: char| !c.is_ascii_uppercase() && !c.is_ascii_digit() && c != ' ')
            .unwrap_or(label.len());
        let name = &label[..end];
        (label[end..].starts_with("-----")
            && (name.ends_with("PRIVATE KEY") || name.ends_with("PRIVATE KEY BLOCK")))
        .then(|| start..start + opening.len() + end + 5)
    })
}

#[cfg(test)]
#[path = "redaction_tests.rs"]
mod tests;
