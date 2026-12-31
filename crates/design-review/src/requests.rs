//! The card with what an agent asks, in every state, with invented facts. No
//! agent asked for anything, and an answer goes nowhere.
use crate::sample::{Scenario, sample};
use gpui_kit::{App, Context, Entity, IntoElement, Render, Role, Window, div, prelude::*, px, rgb};
use std::{
    cell::Cell,
    future::{pending, poll_fn, ready},
    rc::Rc,
    task::{Poll, Waker},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use workspace_ui::{
    Workspace,
    request::{
        Answer, Card, Claim, Container, End, Exact, Host, Image, Left, Limits, Normal,
        Opening as Progress, Outcome, Place, Request, Size, Source, Totals, Wants, Why,
    },
    setup::Later,
    theme::{self, palette},
};

/// 2026-12-20 10:47 UTC.
const ASKED: u64 = 1_797_763_620;
const MINUTE: u64 = 60;
const DAY: u64 = 86_400;
const GIB: u64 = 1 << 30;

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

fn clock() -> SystemTime {
    at(ASKED + 75)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Open,
    /// A folder without a repository.
    Folder,
    FolderFirst,
    Join,
    Above,
    First,
    Inside,
    Reopen,
    Full,
    /// Everything is more than normal, with another image.
    AllAbove,
    /// Another image of the same release and day.
    Twins,
    /// What Macus suggests has an image that the agent did not ask for.
    Mismatch,
    Restricted,
    Hidden,
    NoTotal,
    LittleMemory,
    /// More than one reason, with one that the app does not know.
    Several,
    LongNames,
    /// Without a reason of the agent and without a limit on memory.
    NoLimit,
    /// The app refused what Macus sent.
    Unreadable,
    // After an answer
    Sending,
    Opening,
    OpeningStopped,
    Opened,
    Changed,
    NotNormal,
    Ended,
    NoAccess,
    Elsewhere,
    NotSent,
    Unknown,
    /// The agent lost its access while macOS asked for Touch ID, and then the
    /// owner did not confirm.
    LateNoAccess,
    /// The owner denied it in a terminal while the app checked the answer, and
    /// then the check found none.
    LateDenied,
}
use Scene::*;

const WINDOW: Place = Place::Window;
const PANEL: Place = Place::MenuBar;

/// Each scene, where it is, and the keys that reach it. The focus starts on
/// **Deny**, with the main button after it and the third choice before it.
const SCENES: [(&str, Scene, Place, &str); 52] = [
    ("RequestOpen", Open, WINDOW, "tab shift-tab"),
    ("RequestOpenPanel", Open, PANEL, "tab shift-tab"),
    ("RequestFolder", Folder, WINDOW, "tab shift-tab"),
    ("RequestFolderPanel", Folder, PANEL, "tab shift-tab"),
    ("RequestFolderFirst", FolderFirst, WINDOW, "tab shift-tab"),
    ("RequestJoin", Join, WINDOW, "tab shift-tab"),
    ("RequestJoinPanel", Join, PANEL, "tab shift-tab"),
    ("RequestAbove", Above, WINDOW, "tab shift-tab"),
    ("RequestAbovePanel", Above, PANEL, "tab shift-tab"),
    ("RequestAboveEnd", Above, WINDOW, "end"),
    ("RequestFirst", First, WINDOW, "tab shift-tab"),
    ("RequestFirstPanel", First, PANEL, "tab shift-tab"),
    ("RequestInside", Inside, WINDOW, "tab shift-tab"),
    ("RequestInsidePanel", Inside, PANEL, "tab shift-tab"),
    ("RequestReopen", Reopen, WINDOW, "tab shift-tab"),
    ("RequestFull", Full, WINDOW, "tab shift-tab"),
    ("RequestFullPanel", Full, PANEL, ""),
    ("RequestMain", Above, WINDOW, "tab"),
    ("RequestThird", Above, WINDOW, "shift-tab"),
    ("RequestAllAbove", AllAbove, WINDOW, ""),
    ("RequestAllAbovePanel", AllAbove, PANEL, ""),
    ("RequestMismatch", Mismatch, WINDOW, ""),
    ("RequestRestricted", Restricted, WINDOW, ""),
    ("RequestHidden", Hidden, WINDOW, ""),
    ("RequestNoTotal", NoTotal, WINDOW, ""),
    ("RequestLittleMemory", LittleMemory, WINDOW, ""),
    ("RequestSeveral", Several, WINDOW, ""),
    ("RequestNoLimit", NoLimit, WINDOW, ""),
    ("RequestLongNames", LongNames, WINDOW, ""),
    ("RequestLongNamesPanel", LongNames, PANEL, ""),
    ("RequestUnreadable", Unreadable, WINDOW, ""),
    ("RequestUnreadablePanel", Unreadable, PANEL, ""),
    ("NormalNew", Above, WINDOW, "shift-tab enter"),
    ("NormalFirst", First, WINDOW, "shift-tab enter"),
    ("NormalAllAbove", AllAbove, WINDOW, "shift-tab enter"),
    ("NormalTwins", Twins, WINDOW, "shift-tab enter"),
    (
        "NormalTooLittle",
        Above,
        WINDOW,
        "shift-tab enter shift-tab shift-tab delete 4",
    ),
    (
        "NormalSending",
        Sending,
        WINDOW,
        "shift-tab enter tab enter",
    ),
    ("RequestSending", Sending, WINDOW, "tab enter"),
    ("RequestOpening", Opening, WINDOW, "tab enter"),
    ("RequestOpeningStopped", OpeningStopped, WINDOW, "tab enter"),
    (
        "RequestOpeningStoppedPanel",
        OpeningStopped,
        PANEL,
        "tab enter",
    ),
    ("RequestOpened", Opened, WINDOW, "tab enter"),
    ("RequestChanged", Changed, WINDOW, "tab enter"),
    ("RequestEnded", Ended, WINDOW, "tab enter"),
    ("RequestElsewhere", Elsewhere, WINDOW, "tab enter"),
    (
        "NormalRefused",
        NotNormal,
        WINDOW,
        "shift-tab enter tab enter",
    ),
    ("RequestNoAccess", NoAccess, WINDOW, "tab enter"),
    ("RequestNotSent", NotSent, WINDOW, "tab enter"),
    ("RequestUnknown", Unknown, WINDOW, "tab enter"),
    ("RequestLateNoAccess", LateNoAccess, WINDOW, "tab enter"),
    (
        "RequestLateDenied",
        LateDenied,
        WINDOW,
        "tab enter tab enter",
    ),
];

/// The name of a scene and the keys that reach it.
pub fn scene(index: usize) -> Option<(&'static str, &'static str)> {
    SCENES.get(index).map(|(name, _, _, keys)| (*name, *keys))
}

fn image(day: u64) -> Image {
    Image {
        system: "Debian".into(),
        release: "Debian 12".into(),
        made: at(ASKED - day * DAY),
        digest: format!("sample-{day}"),
    }
}

fn limits(cpus: u64, memory: u64, disk: u64) -> Limits {
    Limits {
        cpus,
        memory: memory * GIB,
        disk: disk * GIB,
    }
}

fn totals(containers: u64, cpus: u64, memory: u64, disk: u64) -> Totals {
    Totals {
        containers,
        cpus,
        memory: memory * GIB,
        disk: disk * GIB,
    }
}

fn normal(memory: u64) -> Normal {
    Normal {
        each: limits(2, memory, 10),
        images: vec![image(2)],
        totals: totals(3, 6, 3 * memory, 30),
    }
}

fn container(scene: Scene) -> Container {
    let shop = Container {
        project: "shop".into(),
        name: "web-preview".into(),
        purpose: "To preview the checkout page".into(),
        image: image(2),
        size: limits(2, 2, 10).into(),
        contained: true,
        now: totals(2, 4, 3, 20),
        opened: None,
        why: vec![Why::Above(normal(1))],
        suggested: Some(normal(2)),
    };
    // The same inside the normal, which waits for another reason.
    let because = |why: Vec<Why>| Container {
        size: limits(2, 1, 10).into(),
        why,
        suggested: None,
        ..shop.clone()
    };
    match scene {
        First => Container {
            project: "billing".into(),
            name: "api-tests".into(),
            purpose: "To run the billing tests".into(),
            now: Totals::default(),
            opened: Some((
                at(ASKED - 3 * MINUTE),
                Source::Repository("acme/billing".into()),
            )),
            why: vec![Why::NoNormal],
            ..shop
        },
        FolderFirst => Container {
            project: "notes".into(),
            name: "link-check".into(),
            purpose: "To check the links in the notes".into(),
            opened: Some((at(ASKED - 3 * MINUTE), Source::Folder("notes".into()))),
            ..container(First)
        },
        Inside => Container {
            project: "docs".into(),
            name: "link-check".into(),
            purpose: "To check the links in the docs".into(),
            now: totals(1, 2, 1, 10),
            ..because(Vec::new())
        },
        AllAbove => Container {
            size: limits(8, 16, 100).into(),
            now: totals(3, 6, 3, 30),
            why: vec![Why::Above(Normal {
                images: vec![image(18)],
                ..normal(1)
            })],
            suggested: Some(Normal {
                each: limits(8, 16, 100),
                images: vec![image(18), image(2)],
                totals: totals(4, 24, 48, 300),
            }),
            ..shop
        },
        Twins => {
            let twin = |digest: &str| Image {
                digest: digest.into(),
                ..image(2)
            };
            let (old, new) = (
                twin("sha256:3f1c9a07b2c4e2b4"),
                twin("sha256:8d20c51be9a19a1f"),
            );
            Container {
                image: new.clone(),
                why: vec![Why::Above(Normal {
                    images: vec![old.clone()],
                    ..normal(1)
                })],
                suggested: Some(Normal {
                    images: vec![old, new],
                    ..normal(2)
                }),
                ..shop
            }
        }
        Mismatch => Container {
            suggested: Some(Normal {
                images: vec![image(18)],
                ..normal(2)
            }),
            ..shop
        },
        Restricted => because(vec![Why::Restricted(vec!["security.nesting".into()])]),
        Hidden => because(vec![Why::Hidden(vec!["cloud-init.user-data".into()])]),
        NoTotal => because(vec![Why::NoTotal(1)]),
        LittleMemory => because(vec![Why::LittleMemory]),
        Several => Container {
            why: vec![
                Why::Above(normal(1)),
                Why::Unknown("quiet_hours".into()),
                Why::LittleMemory,
                Why::LittleDisk,
            ],
            ..shop
        },
        NoLimit => Container {
            purpose: String::new(),
            size: Size {
                memory: None,
                ..limits(2, 2, 10).into()
            },
            suggested: None,
            ..shop
        },
        LongNames => {
            let long = |name: &str| format!("{name}-").repeat(12)[..63].to_owned();
            Container {
                project: long("sample-project"),
                name: long("sample-container"),
                purpose: "To show what a purpose looks like that is much longer than one line, \
                          and that goes on for a while to say more than anybody needs"
                    .into(),
                ..shop
            }
        }
        _ => shop,
    }
}

fn asks_for_container(scene: Scene) -> bool {
    !matches!(
        scene,
        Open | Folder | Join | Reopen | Full | Opening | OpeningStopped | Opened
    )
}

fn request(scene: Scene) -> Request {
    if scene == Unreadable {
        return Request {
            wants: Wants::Unreadable,
            exact: None,
            ..request(Above)
        };
    }
    if asks_for_container(scene) {
        let container = container(scene);
        let size = container.size;
        // Without a limit, the agent sent none.
        let limits = [
            size.cpus.map(|cpus| format!("{cpus} CPUs")),
            size.memory
                .map(|bytes| format!("{} GiB memory", bytes / GIB)),
            size.disk.map(|bytes| format!("{} GiB disk", bytes / GIB)),
        ];
        let limits = Vec::from_iter(limits.into_iter().flatten()).join(", ");
        let image = match scene {
            Twins => "debian/12@sha256:8d20c51b…9a1f",
            _ => "debian/12@sha256:3f1c9a07…e2b4",
        };
        let some = |(name, value): (&str, String)| (name.to_owned(), Some(value));
        let mut values = Vec::from(
            [
                ("project", container.project.clone()),
                ("name", container.name.clone()),
                ("type", "container".into()),
                ("image", image.into()),
                ("limits", limits),
            ]
            .map(some),
        );
        match scene {
            Restricted => values.push(("security.nesting".into(), Some("true".into()))),
            Hidden => values.push(("cloud-init.user-data".into(), None)),
            _ => {}
        }
        return Request {
            id: "sample-request".into(),
            agent: "Claude Code".into(),
            asked: at(ASKED),
            ends: at(ASKED + 5 * MINUTE),
            wants: Wants::CreateContainer(Box::new(container)),
            exact: Some(Exact {
                tool: "incus_instance_create".into(),
                values,
            }),
        };
    }
    let claim = match scene {
        Folder => Claim {
            project: "notes".into(),
            source: Source::Folder("notes".into()),
        },
        _ => Claim {
            project: "billing".into(),
            source: Source::Repository("acme/billing".into()),
        },
    };
    let (name, value) = match &claim.source {
        _ if scene == Join => ("repository", "acme/shop".to_owned()),
        Source::Repository(address) => ("repository", address.clone()),
        Source::Folder(name) => ("folder", name.clone()),
    };
    Request {
        id: "sample-request".into(),
        agent: if scene == Join {
            "Codex"
        } else {
            "Claude Code"
        }
        .into(),
        asked: at(ASKED),
        ends: at(ASKED + DAY),
        wants: match scene {
            Join => Wants::JoinProject {
                project: "shop".into(),
                repository: "acme/shop".into(),
                owner: "Claude Code".into(),
                containers: vec!["web-build".into(), "postgres".into()],
            },
            Reopen => Wants::ReopenProject {
                claim,
                closed: at(ASKED - 8 * DAY),
                containers: 2,
            },
            Full => Wants::NoMoreProjects { claim, most: 64 },
            _ => Wants::OpenProject { claim },
        },
        // The approved look has none for a project that comes back, or that
        // cannot be opened.
        exact: (!matches!(scene, Reopen | Full)).then(|| Exact {
            tool: "macus_project_request".into(),
            values: vec![(name.into(), Some(value))],
        }),
    }
}

fn opening(scene: Scene) -> Progress {
    let after = |seconds| Some(at(ASKED + seconds));
    // The project and the agent that the card asked about.
    let asked = request(scene);
    let project = match asked.wants {
        Wants::OpenProject { claim } | Wants::ReopenProject { claim, .. } => claim.project,
        Wants::JoinProject { project, .. } => project,
        _ => "billing".into(),
    };
    Progress {
        request_id: asked.id,
        project,
        agent: asked.agent,
        approved: at(ASKED + 31),
        made: after(33),
        access: after(34).filter(|_| scene == Opened),
        stopped: after(43).filter(|_| scene == OpeningStopped),
    }
}

/// A result that comes only after the end of the request.
#[derive(Default)]
struct Late {
    expected: Cell<bool>,
    ended: Cell<bool>,
    waker: Cell<Option<Waker>>,
}

impl Late {
    fn result(self: &Rc<Self>, outcome: Outcome) -> Later<Outcome> {
        self.expected.set(true);
        let (late, mut outcome) = (self.clone(), Some(outcome));
        Box::pin(poll_fn(move |cx| {
            if late.ended.get() {
                return outcome.take().map_or(Poll::Pending, Poll::Ready);
            }
            late.waker.set(Some(cx.waker().clone()));
            Poll::Pending
        }))
    }

    /// Once the card waits for the result, the request ends, and then the
    /// result comes.
    fn end(&self, scene: Scene, card: &Entity<Card>, window: &mut Window, cx: &mut App) {
        if !self.expected.get() || self.ended.replace(true) {
            return;
        }
        let end = match scene {
            LateNoAccess => End::NoAccess(at(ASKED + MINUTE)),
            _ => End::Answered { approved: false },
        };
        card.update(cx, |card, cx| card.end("sample-request", end, window, cx));
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }
}

/// What the adapter would supply.
fn host(scene: Scene, late: &Rc<Late>) -> Host {
    let (answers, checks) = (late.clone(), late.clone());
    let ended = |end| Outcome::Ended(end);
    Host {
        answer: Rc::new(move |request, answer| {
            let outcome = match (scene, answer) {
                (Sending, _) => return Box::pin(pending()),
                (LateNoAccess, _) => return answers.result(Outcome::NotConfirmed),
                (Unknown | LateDenied, _) => Outcome::Unknown,
                (_, Answer::Deny) => Outcome::Done,
                (Changed, _) => Outcome::Changed(Box::new(Request {
                    wants: Wants::CreateContainer(Box::new(Container {
                        why: vec![Why::Above(Normal {
                            totals: totals(2, 6, 3, 30),
                            ..normal(1)
                        })],
                        ..container(Above)
                    })),
                    ..request.clone()
                })),
                (NotNormal, Answer::ApproveAsNormal(_)) => Outcome::NotNormal,
                (Ended, _) => ended(End::Time),
                (NoAccess, _) => ended(End::NoAccess(at(ASKED + 2 * MINUTE))),
                (Elsewhere, _) => ended(End::Answered { approved: false }),
                (NotSent, _) => Outcome::NotSent,
                (scene, _) if asks_for_container(scene) => Outcome::Done,
                (scene, _) => Outcome::Opening(opening(scene)),
            };
            Box::pin(ready(outcome))
        }),
        check: Rc::new(move |_| match scene {
            LateDenied => checks.result(Outcome::NotSent),
            _ => Box::pin(ready(Outcome::Unknown)),
        }),
        again: Rc::new(|_| {}),
        cancel: Rc::new(|_| {}),
        confirms: true,
        clock,
    }
}

/// A scene over the app, which does not know of the request.
pub struct Requests {
    app: Entity<Workspace>,
    index: usize,
    card: Option<(Entity<Card>, Place)>,
}

impl Requests {
    pub fn new(index: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let app = cx.new(|cx| {
            let update = sample(Scenario::Healthy);
            let mut view = Workspace::new(update.observation.clone(), window, cx);
            view.embed();
            view.use_clock(crate::sample::clock);
            view.offer_instances(|| {}, |_| {}, cx);
            view.receive(update, cx);
            view
        });
        let mut requests = Self {
            app,
            index,
            card: None,
        };
        let place = SCENES[index].2;
        requests.open(place, window, cx);
        requests
    }

    fn open(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) -> Entity<Card> {
        let scene = SCENES[self.index].1;
        let late = Rc::new(Late::default());
        let card = cx.new(|cx| Card::new(request(scene), host(scene, &late), place, window, cx));
        cx.observe_in(&card, window, move |_, card, window, cx| {
            late.end(scene, &card, window, cx);
        })
        .detach();
        cx.subscribe_in(&card, window, |this, _, left: &Left, window, cx| {
            this.card = None;
            if *left == Left::ForWindow {
                let card = this.open(Place::Window, window, cx);
                card.update(cx, |card, cx| card.show_normal(window, cx));
            }
            cx.notify();
        })
        .detach();
        self.card = Some((card.clone(), place));
        card
    }
}

impl Render for Requests {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let card = self.card.as_ref().map(|(card, place)| match place {
            Place::Window => card.clone().into_any_element(),
            // Where the panel of the menu bar would be.
            Place::MenuBar => div()
                .absolute()
                .top(px(42.))
                .right(px(18.))
                .bottom(px(18.))
                .flex()
                .flex_col()
                .child(card.clone())
                .into_any_element(),
        });
        let closed = card.is_none().then(|| {
            const WORDS: &str = "The card is closed. Next scenario shows another.";
            div()
                .id("request-closed")
                .role(Role::Status)
                .aria_label(WORDS)
                .absolute()
                .bottom(px(theme::PAGE))
                .left(px(theme::SIDEBAR + theme::PAGE))
                .p(px(theme::GAP))
                .rounded(px(theme::CARD_RADIUS))
                .bg(rgb(p.surface))
                .border_1()
                .border_color(rgb(p.control))
                .child(WORDS)
        });
        div()
            .relative()
            .size_full()
            .child(self.app.clone())
            .children(card)
            .children(closed)
    }
}
