//! The item in the Mac's menu bar.
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSMenu, NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::NSString;
use observation::{Connection, Update};
use std::cell::OnceCell;

/// One shell at a time can be open.
const SHELL: &str = "Shell open in 1 instance";

define_class!(
    /// Runs what **Quit Macus** does. AppKit's own way to quit cannot ask.
    // SAFETY: NSObject has no rules for its subclasses, and this one does
    // not implement Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Box<dyn Fn()>]
    struct Quit;

    impl Quit {
        // SAFETY: an action has one argument, its sender, and no result.
        #[unsafe(method(quitMacus:))]
        fn quit(&self, _: Option<&AnyObject>) {
            self.ivars()();
        }
    }
);

impl Quit {
    fn new(main: MainThreadMarker, run: Box<dyn Fn()>) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(run);
        // SAFETY: NSObject's init takes nothing and returns the object.
        unsafe { msg_send![super(this), init] }
    }
}

/// Show the app's window again and bring the app to the front.
pub fn unhide() {
    let main = MainThreadMarker::new().expect("GPUI main thread");
    NSApplication::sharedApplication(main).unhide(None);
}

pub struct Status {
    item: Retained<NSStatusItem>,
    summary: Retained<NSMenuItem>,
    detail: Retained<NSMenuItem>,
    shell: Retained<NSMenuItem>,
    quit: Retained<NSMenuItem>,
    /// The menu item does not keep it.
    target: OnceCell<Retained<Quit>>,
    main: MainThreadMarker,
}

impl Status {
    pub fn new() -> Self {
        let main = MainThreadMarker::new().expect("GPUI main thread");
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let menu = NSMenu::new(main);
        let summary = NSMenuItem::new(main);
        let detail = NSMenuItem::new(main);
        menu.addItem(&summary);
        menu.addItem(&detail);
        let shell = NSMenuItem::new(main);
        shell.setTitle(&NSString::from_str(SHELL));
        shell.setHidden(true);
        menu.addItem(&shell);
        menu.addItem(&NSMenuItem::separatorItem(main));
        // SAFETY: standard one-sender NSApplication actions, dispatched by
        // AppKit through the responder chain on its main thread.
        let quit = unsafe {
            let empty = NSString::from_str("");
            let _ = menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str("Show Macus"),
                Some(sel!(unhide:)),
                &empty,
            );
            menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str("Quit Macus"),
                Some(sel!(terminate:)),
                &NSString::from_str("q"),
            )
        };
        item.setMenu(Some(&menu));
        Self {
            item,
            summary,
            detail,
            shell,
            quit,
            target: OnceCell::new(),
            main,
        }
    }

    /// Do this when the owner chooses to quit, instead of quitting at once.
    pub fn on_quit(&self, run: impl Fn() + 'static) {
        let target = self
            .target
            .get_or_init(|| Quit::new(self.main, Box::new(run)));
        // SAFETY: the target has this method and lives as long as the item.
        unsafe {
            self.quit.setTarget(Some(target));
            self.quit.setAction(Some(sel!(quitMacus:)));
        }
    }

    #[cfg(test)]
    #[allow(dead_code)] // Only `tests/menu.rs` runs on the main thread.
    pub fn menu(&self) -> Retained<NSMenu> {
        self.item.menu(self.main).expect("a menu")
    }

    /// Say whether a shell is open, also while the window is hidden.
    pub fn shell(&self, open: bool) {
        self.shell.setHidden(!open);
    }

    pub fn visible(&self) -> bool {
        self.item.isVisible()
    }

    pub fn refresh(&self, update: &Update) {
        let obs = &update.observation;
        let label = match (obs.connection(), obs.snapshot()) {
            (Connection::Live, Some(s)) => format!("{:?}", s.health),
            (state, _) => format!("{state:?}"),
        };
        let title = NSString::from_str(&format!("Macus · {label}"));
        if let Some(button) = self.item.button(self.main) {
            button.setTitle(&title);
        }
        self.summary.setTitle(&title);
        self.detail.setTitle(&NSString::from_str(&update.detail));
    }
}

impl Drop for Status {
    fn drop(&mut self) {
        NSStatusBar::systemStatusBar().removeStatusItem(&self.item);
    }
}
