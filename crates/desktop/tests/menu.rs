//! The menu bar item, with real AppKit parts. The menu is never opened, so
//! this shows an item for a moment and takes no input.
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../src/menu.rs"]
mod menu;

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use std::{cell::Cell, rc::Rc};

    let main = MainThreadMarker::new().expect("the main thread");
    let _app = NSApplication::sharedApplication(main);
    let status = menu::Status::new();
    let shown = || -> Vec<String> {
        let items = status.menu().itemArray();
        let shown = items.iter().filter(|item| !item.isHidden());
        shown.map(|item| item.title().to_string()).collect()
    };
    let shell = "Shell open in 1 instance".to_owned();

    // It says that a shell is open only while one is.
    assert!(!shown().contains(&shell));
    status.shell(true);
    assert!(shown().contains(&shell));
    status.shell(false);
    assert!(!shown().contains(&shell));

    // Quitting asks this app, and the item still works a second time.
    let quits = Rc::new(Cell::new(0));
    let count = quits.clone();
    status.on_quit(move || count.set(count.get() + 1));
    let menu = status.menu();
    let last = menu.numberOfItems() - 1;
    let quit = menu.itemAtIndex(last).expect("an item");
    assert_eq!(quit.title().to_string(), "Quit Macus");
    for times in 1..=2 {
        menu.performActionForItemAtIndex(last);
        assert_eq!(quits.get(), times);
    }
    drop(status);
    println!("The menu bar item works.");
}

#[cfg(not(target_os = "macos"))]
fn main() {}
