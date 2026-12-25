use super::*;

fn luminance(rgb: u32) -> f64 {
    let channel = |shift: u32| {
        let c = f64::from((rgb >> shift) & 255) / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Every color but the one closest to the background can be read on it.
#[test]
fn the_colors_can_be_read() {
    for (name, theme) in [("dark", DARK), ("light", LIGHT)] {
        let mut on_page = theme.ansi.map(|c| contrast(c, theme.background));
        println!("{name}: {on_page:.2?}");
        on_page.sort_by(f64::total_cmp);
        assert!(on_page[1] >= 4.5, "{name}: {on_page:.2?}");
        for (what, a, b) in [
            ("text", theme.foreground, theme.background),
            ("selected text", theme.foreground, theme.selection),
            ("text under the cursor", theme.background, theme.cursor),
        ] {
            assert!(contrast(a, b) >= 4.5, "{name}: {what}");
        }
        // Text of a shell that has ended is drawn fainter.
        let mix = |shift: u32| {
            let at = |c: u32| f64::from((c >> shift) & 255);
            let faint = f64::from(crate::view::ENDED);
            let mixed = at(theme.foreground) * faint + at(theme.background) * (1. - faint);
            (mixed.round() as u32) << shift
        };
        let ended = mix(16) | mix(8) | mix(0);
        assert!(contrast(ended, theme.background) >= 4.5, "{name}: ended");
    }
}

#[test]
fn numbers_become_colors() {
    let none = Chosen::default();
    let at = |color, flags| DARK.resolve(color, flags, &none);
    let plain = Flags::empty();
    assert_eq!(at(Color::Named(NamedColor::Red), plain), DARK.ansi[1]);
    // Bold is brighter, because only the regular font is bundled.
    assert_eq!(at(Color::Named(NamedColor::Red), Flags::BOLD), DARK.ansi[9]);
    assert_eq!(at(Color::Indexed(12), plain), DARK.ansi[12]);
    // The cube and the grays that every terminal shares.
    assert_eq!(at(Color::Indexed(16), plain), 0x000000);
    assert_eq!(at(Color::Indexed(196), plain), 0xff0000);
    assert_eq!(at(Color::Indexed(110), plain), 0x87afd7);
    assert_eq!(at(Color::Indexed(232), plain), 0x080808);
    assert_eq!(at(Color::Indexed(255), plain), 0xeeeeee);
    let own = Rgb { r: 1, g: 2, b: 3 };
    assert_eq!(at(Color::Spec(own), Flags::BOLD), 0x010203);
    let foreground = Color::Named(NamedColor::Foreground);
    assert_eq!(at(foreground, plain), DARK.foreground);
}
