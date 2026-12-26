use super::*;

fn sent(text: &str, one_block: bool) -> String {
    let content = Paste::new(text).unwrap().content(one_block);
    String::from_utf8(content.into_bytes()).unwrap()
}

#[test]
fn control_characters_are_removed() {
    let all: String = (0..=0x9f).filter_map(char::from_u32).collect();
    let printable: String = (' '..='~').collect();
    // Tab, then the line feed and the carriage return as line breaks.
    assert_eq!(sent(&all, false), format!("\t\r\r{printable}"));
    assert_eq!(sent("a\x1b[31mb\x07\x03\u{9b}c", false), "a[31mbc");
    assert_eq!(sent("é 世界 👍 e\u{301}", false), "é 世界 👍 e\u{301}");
}

#[test]
fn nothing_ends_a_bracketed_paste_early() {
    for text in [
        "one\x1b[201~two",
        "one\u{9b}201~two",
        "one\x1b[201~\x1b[201~two",
    ] {
        assert_eq!(sent(text, true), "\x1b[200~onetwo\x1b[201~", "{text:?}");
    }
    // Taking one out must not make another.
    for text in [
        "one\x1b\x1b[201~[201~two",
        "one\x1b[20\x1b[201~1~two",
        "one\x1b[2\x0001~two",
    ] {
        let sent = sent(text, true);
        let inside = sent
            .strip_prefix("\x1b[200~")
            .and_then(|s| s.strip_suffix("\x1b[201~"))
            .unwrap();
        assert!(!inside.contains(['\x1b', '\u{9b}']), "{inside:?}");
    }
}

#[test]
fn every_line_break_is_the_return_key() {
    for text in ["a\nb\nc", "a\r\nb\r\nc", "a\rb\rc", "a\r\nb\rc"] {
        let paste = Paste::new(text).unwrap();
        assert!(paste.has_break());
        assert_eq!(paste.lines(), 3, "{text:?}");
        assert_eq!(sent(text, false), "a\rb\rc", "{text:?}");
        assert_eq!(sent(text, true), "\x1b[200~a\rb\rc\x1b[201~", "{text:?}");
    }
    // One line that would run at once.
    let one = Paste::new("a\n").unwrap();
    assert!(one.has_break() && one.lines() == 1);
    assert!(!Paste::new("a\tb").unwrap().has_break());
    assert!(Paste::new("\x1b\x07").unwrap().is_empty());
}

#[test]
fn the_question_shows_the_first_lines() {
    let text = format!("a\tb\n{}\n3\n4\n5\n6\n7\n", "x".repeat(200));
    let (shown, more) = Paste::new(&text).unwrap().first();
    let long = "x".repeat(80) + "…";
    assert_eq!(shown, ["a b", &long, "3", "4", "5"]);
    assert_eq!(more, 2);
    let (shown, more) = Paste::new("one\ntwo").unwrap().first();
    assert_eq!((shown.len(), more), (2, 0));
    // The text itself stays as it was copied.
    let marks = "a\u{202e}b\u{200b}c\nd";
    let paste = Paste::new(marks).unwrap();
    assert_eq!(paste.first().0, ["a\u{fffd}b\u{fffd}c", "d"]);
    assert_eq!(sent(marks, false), marks.replace('\n', "\r"));
}

#[test]
fn the_question_shows_what_cannot_be_seen() {
    let shown = |text: &str| Paste::new(text).unwrap().first().0.remove(0);
    let mut hidden: Vec<char> = "\u{ad}\u{34f}\u{61c}\u{115f}\u{1160}\u{17b4}\u{180b}\u{180e}\
        \u{200b}\u{200d}\u{202e}\u{2060}\u{2066}\u{206f}\u{3164}\u{fe00}\u{fe0e}\u{fe0f}\u{feff}\
        \u{ffa0}\u{fff9}\u{1d173}\u{e0100}\u{e01ef}"
        .chars()
        .collect();
    hidden.extend('\u{e0000}'..='\u{e007f}');
    for c in hidden {
        assert_eq!(shown(&format!("l{c}s")), "l\u{fffd}s", "{:x}", c as u32);
        assert_eq!(shown(&c.to_string()), "\u{fffd}", "{:x}", c as u32);
    }
    // Letters, accents, wide characters and spaces are what they look like.
    for text in [
        "é e\u{301} ñ",
        "世界 こんにちは",
        "한국어",
        "a\u{a0}b",
        "👍🏽 🇯🇵",
    ] {
        assert_eq!(shown(text), text);
    }
}

/// Many emoji have a mark for their color. It hides nothing there, but a second
/// one or one after a letter could.
#[test]
fn the_color_of_an_emoji_is_no_hidden_mark() {
    let shown = |text: &str| Paste::new(text).unwrap().first().0.remove(0);
    for text in [
        "❤\u{fe0f}",
        "☎\u{fe0f} ✔\u{fe0f}",
        "1\u{fe0f}\u{20e3}",
        "🌶\u{fe0f}",
    ] {
        assert_eq!(shown(text), text);
    }
    let twice = shown("❤\u{fe0f}\u{fe0f}\u{fe01}");
    assert_eq!(twice, "❤\u{fe0f}\u{fffd}\u{fffd}");
    assert_eq!(shown("rm 1\u{fe0f} x"), "rm 1\u{fffd} x");
    assert_eq!(shown("a\u{fe0f}\u{20e3}"), "a\u{fffd}\u{20e3}");
    // The mark for plain text changes nothing on these.
    assert_eq!(shown("❤\u{fe0e}"), "❤\u{fffd}");
    // Symbols without color, also between others that can have it, and emoji
    // that have it without a mark.
    for c in "⌀←─☙✁⤀⬀🂡⌚👍🦀".chars() {
        assert_eq!(shown(&format!("{c}\u{fe0f}")), format!("{c}\u{fffd}"));
        assert_eq!(shown(&format!("{c}\u{fe0e}")), format!("{c}\u{fffd}"));
    }
    // At the edge of what is shown, the mark still belongs to its symbol.
    let edge = format!("{}❤\u{fe0f}", "x".repeat(79));
    assert_eq!(shown(&edge), format!("{}❤…", "x".repeat(79)));
}

#[test]
fn the_symbols_that_can_have_color_are_a_plain_list() {
    let all: Vec<char> = COLORED.chars().collect();
    assert_eq!(all.len(), 207);
    assert!(all.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(!all.iter().any(|&c| c.is_ascii() || hidden(c)));
}

#[test]
fn too_much_is_refused_as_a_whole() {
    let most = "x".repeat(LIMIT);
    assert_eq!(sent(&most, false).len(), LIMIT);
    assert_eq!(Paste::new(&(most + "y")).unwrap_err(), TooLong);
}

#[test]
fn debug_output_hides_the_text() {
    let paste = Paste::new("marked text").unwrap();
    assert_eq!(format!("{paste:?}"), "Paste(..)");
    assert_eq!(format!("{:?}", paste.content(true)), "Content(..)");
}
