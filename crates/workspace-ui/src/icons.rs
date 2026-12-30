//! Every icon that the pages of Macus need, named after what it stands for.
//! A page takes its icons from here, so that one thing looks the same
//! everywhere and the list of a candidate changes in one place.
use gpui_kit::assets::IconName;

macro_rules! icons {
    ($($(#[$doc:meta])* $name:ident = $icon:path, $use:literal;)*) => {
        $($(#[$doc])* pub const $name: IconName = $icon;)*

        /// Each icon with its use, for the gallery and the tests.
        pub const ALL: &[(IconName, &str)] = &[$(($name, $use)),*];
    };
}

icons! {
    // Places
    NOW = IconName::LayoutGrid, "Now";
    MAP = IconName::Network, "Map";
    HISTORY = IconName::RotateCcwClock, "History";
    PROJECT = IconName::Folder, "Project";
    /// An agent, whoever made it. The app shows no logo of another company.
    AGENT = IconName::Bot, "Agent";
    THIS_MAC = IconName::Laptop, "This Mac";
    /// A container or a virtual machine.
    INSTANCE = IconName::Box, "Instance";
    SETTINGS = IconName::Settings, "Settings";
    REPOSITORY = IconName::FolderGit2, "Repository";
    NETWORK = IconName::Globe, "Network and internet";
    /// Several agents in one project.
    AGENTS = IconName::UsersRound, "Agents of a project";

    // Requests
    ASK = IconName::Hand, "Waits for the owner";
    SEES = IconName::Eye, "Can see";
    HIDDEN = IconName::EyeOff, "Can't be shown";
    PRIVATE = IconName::Lock, "No access";
    MEMORY = IconName::MemoryStick, "Memory";
    DISK = IconName::HardDrive, "Disk";
    NESTING = IconName::Boxes, "Containers in a container";
    APPROVE = IconName::FingerprintPattern, "Approve";
    /// The limits that the owner approved for an agent in a project.
    NORMAL = IconName::ShieldCheck, "Normal of an agent";

    // Controls
    FIND = IconName::Search, "Find";
    BACK = IconName::ChevronLeft, "Back";
    NEXT = IconName::ChevronRight, "Leads to a next step";
    CLOSE = IconName::Close, "Close";
    ADD = IconName::Plus, "Add or connect";
    TILES = IconName::LayoutGrid, "Show as tiles";
    LIST = IconName::List, "Show as a list";
    TERMINAL = IconName::Terminal, "Open terminal";
    COPY = IconName::Copy, "Copy";
    REFRESH = IconName::RefreshCw, "Try again";
    CHOOSE = IconName::ChevronsUpDown, "Choose from a list";
    ZOOM_IN = IconName::Plus, "Zoom in";
    ZOOM_OUT = IconName::Minus, "Zoom out";

    // States. `Meaning` gives each its color.
    DONE = IconName::Check, "Works or done";
    PROGRESS = IconName::Loader, "In progress";
    STALE = IconName::ClockAlert, "Last known";
    FAILED = IconName::CircleX, "Failed";
    /// Stopped, not set up, or a step that has not begun.
    NEUTRAL = IconName::CircleDashed, "Neither working nor failed";
    NOTE = IconName::Info, "Something to know";
    WARNING = IconName::TriangleAlert, "Something to fix";
}
