use super::*;
use crate::tests::{activate, announced, labels, nodes, tree};
use gpui_kit::{
    Bounds, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, Pixels, TestAppContext,
    VisualTestContext, base::Root, component::ThemeMode, px, size,
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future::poll_fn,
    task::{Poll, Waker},
    time::UNIX_EPOCH,
};

/// 2026-12-20 10:47 UTC.
const ASKED: u64 = 1_797_763_620;
const DAY: u64 = 86_400;
const GIB: u64 = totals::GIB;

fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}

thread_local! {
    static NOW: Cell<u64> = const { Cell::new(ASKED + 60) };
}

fn clock() -> SystemTime {
    at(NOW.get())
}

fn moment() -> words::Moment {
    words::Moment {
        now: clock(),
        zone: TimeZone::UTC,
    }
}

fn image(days: u64) -> Image {
    Image {
        system: "Debian".into(),
        release: "Debian 12".into(),
        made: at(ASKED - days * DAY),
        digest: format!("sample-{days}"),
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

fn container() -> Container {
    Container {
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
    }
}

fn first() -> Container {
    Container {
        now: Totals::default(),
        opened: Some((at(ASKED - 180), Source::Repository("acme/billing".into()))),
        project: "billing".into(),
        why: vec![Why::NoNormal],
        ..container()
    }
}

fn because(why: Vec<Why>) -> Container {
    Container { why, ..container() }
}

fn wants(wants: Wants) -> Request {
    Request {
        id: "sample".into(),
        agent: "Claude Code".into(),
        asked: at(ASKED),
        ends: at(ASKED + 300),
        wants,
        exact: Some(Exact {
            tool: "sample_tool".into(),
            values: vec![
                ("name".into(), Some("value".into())),
                ("secret".into(), None),
            ],
        }),
    }
}

fn create(container: Container) -> Request {
    wants(Wants::CreateContainer(Box::new(container)))
}

fn claim(project: &str) -> Claim {
    Claim {
        project: project.into(),
        source: Source::Repository(format!("acme/{project}")),
    }
}

/// Shared with the workspace overlay tests so the opening belongs to this request.
pub(crate) fn approval() -> (Request, Opening) {
    (open(), opening())
}

fn open() -> Request {
    Request {
        ends: at(ASKED + DAY),
        ..wants(Wants::OpenProject {
            claim: claim("billing"),
        })
    }
}

fn opening() -> Opening {
    Opening {
        request_id: "sample".into(),
        project: "billing".into(),
        agent: "Claude Code".into(),
        approved: at(ASKED + 31),
        made: Some(at(ASKED + 33)),
        access: None,
        stopped: None,
    }
}

fn plain(request: &Request) -> words::Face {
    words::face(request, Place::Window, None, &moment()).unwrap()
}

fn titles(reason: &words::Reason) -> Vec<&str> {
    reason.items.iter().map(|item| &item.title[..]).collect()
}

fn rows(container: Container) -> Vec<[String; 3]> {
    let reason = plain(&create(container)).reason.unwrap();
    let rows = reason.items.into_iter().flat_map(|item| item.rows);
    rows.map(|row| [row.name, row.wants, row.normal]).collect()
}

// The words

#[test]
fn only_what_differs_stands_beside_the_normal() {
    let row = |row: [&str; 3]| row.map(String::from);
    assert_eq!(
        rows(container()),
        [
            row(["Memory", "2 GiB", "Normal: 1 GiB"]),
            row(["Memory of all containers in shop", "5 GiB", "Normal: 3 GiB"]),
        ]
    );
    // The same amount is normal.
    assert!(rows(because(vec![Why::Above(normal(2))])).is_empty());
    let other = |image: Image| {
        let images = vec![image];
        let normal = Normal {
            images,
            ..normal(2)
        };
        rows(because(vec![Why::Above(normal)]))
    };
    let old = other(image(18));
    assert_eq!(old, [row(["Image", "18 December", "Normal: 2 December"])]);
    let release = other(Image {
        release: "Debian 11".into(),
        ..image(18)
    });
    assert_eq!(release, [row(["Image", "Debian 12", "Normal: Debian 11"])]);
    let same_day = other(Image {
        digest: "another".into(),
        ..image(2)
    });
    assert_eq!(
        same_day,
        [row(["Image", "Another one", "Normal: 18 December"])]
    );
    // One of several is normal, and another one is not.
    let several = |days: [u64; 2]| {
        let images = days.map(image).into();
        rows(because(vec![Why::Above(Normal {
            images,
            ..normal(2)
        })]))
    };
    assert!(several([18, 2]).is_empty());
    let none = several([18, 9]);
    assert_eq!(none, [row(["Image", "18 December", "Normal: 2 others"])]);
    // Without a limit there is no total to compare.
    let endless = Container {
        size: Size {
            memory: None,
            ..limits(2, 2, 10).into()
        },
        ..container()
    };
    assert!(endless.proposal().is_none());
    assert_eq!(
        rows(endless),
        [row(["Memory", "No limit", "Normal: 1 GiB"])]
    );
}

#[test]
fn every_reason_shows_and_a_warning_is_first() {
    let several = because(vec![
        Why::Above(normal(1)),
        Why::Restricted(vec!["security.nesting".into()]),
        Why::Unknown("quiet_hours".into()),
        Why::NoTotal(1),
        Why::LittleDisk,
        Why::LittleMemory,
        Why::Hidden(vec!["cloud-init.user-data".into()]),
    ]);
    assert!(several.proposal().is_none());
    let reason = plain(&create(several)).reason.unwrap();
    assert_eq!(reason.tone, words::Tone::Warning);
    assert_eq!(
        titles(&reason),
        [
            "Macus can’t show you everything",
            "Little memory is free now",
            "Little disk is free now",
            "Macus asks for a reason that this app doesn’t know",
            "Always asks",
            "The total of shop isn’t known",
            "Goes beyond your normal",
        ]
    );
    let said = reason.said();
    assert!(said.contains("The value of cloud-init.user-data is hidden. It can run commands"));
    assert!(said.contains("Macus calls it quiet_hours."), "{said}");
    assert!(said.contains("Memory: 2 GiB. Normal: 1 GiB."), "{said}");
    // The total is not known, so none is compared.
    assert!(!said.contains("Memory of all"), "{said}");

    let inside = plain(&create(because(Vec::new())));
    assert_eq!(titles(&inside.reason.unwrap()), ["Inside your normal"]);
    assert!(inside.third.is_none());
    assert_eq!(inside.note, "Works once. Ends at 10:52.");
}

#[test]
fn the_third_choice_needs_a_suggestion_and_nothing_that_always_asks() {
    let third = |container| plain(&create(container)).third.map(|[title, _]| title);
    let new = "Approve and make this the new normal…";
    assert_eq!(third(container()).as_deref(), Some(new));
    let first = third(first());
    assert_eq!(first.as_deref(), Some("Approve and make this the normal…"));
    let warned = because(vec![Why::Above(normal(1)), Why::LittleMemory]);
    assert_eq!(third(warned).as_deref(), Some(new));
    assert_eq!(plain(&create(container())).note, "Ends at 10:52.");
    for never in [
        Why::Hidden(vec!["a".into()]),
        Why::Restricted(vec!["a".into()]),
        Why::Unknown("a".into()),
    ] {
        assert!(third(because(vec![Why::Above(normal(1)), never])).is_none());
    }
    assert!(third(because(vec![Why::LittleMemory])).is_none());
    let without = [
        Container {
            suggested: None,
            ..container()
        },
        Container {
            contained: false,
            ..container()
        },
    ];
    for without in without {
        assert!(third(without).is_none());
    }
}

#[test]
fn nothing_is_said_that_the_product_did_not_say() {
    // It has access to more, so the card does not say that it has none.
    let open = plain(&create(Container {
        contained: false,
        ..container()
    }));
    assert_eq!(open.points.len(), 2);
    assert_eq!(plain(&create(container())).points.len(), 4);
    // Without a purpose only the time is there.
    let silent = plain(&create(Container {
        purpose: "  ".into(),
        ..container()
    }));
    assert_eq!(silent.about, "Asked at 10:47.");
    let nests = plain(&create(because(vec![Why::Restricted(vec![
        "security.nesting".into(),
    ])])));
    let last = nests.points.last().unwrap();
    assert_eq!(last.text, "That’s what security.nesting does");
    let unknown = |all| plain(&create(because(vec![Why::NoTotal(all)]))).points;
    assert_eq!(unknown(1).last().unwrap().text, "1 of them has no limit");
    assert_eq!(unknown(2).last().unwrap().text, "2 of them have no limit");
}

/// It has no repository, and nothing says that it has one.
#[test]
fn a_folder_is_named_as_a_folder() {
    let claim = || Claim {
        project: "notes".into(),
        source: Source::Folder("notes".into()),
    };
    let kinds = [
        Wants::OpenProject { claim: claim() },
        Wants::NoMoreProjects {
            claim: claim(),
            most: 64,
        },
        Wants::ReopenProject {
            claim: claim(),
            closed: at(ASKED - DAY),
            containers: 2,
        },
    ];
    for kind in kinds {
        let face = plain(&wants(kind));
        assert_eq!(face.about, "For the folder notes. Asked at 10:47.");
        let says = &face.points[0];
        assert_eq!(says.title, "Claude Code says it works in the folder notes");
        assert_eq!(says.text, "Macus can’t check this");
        assert!(says.icon == crate::icons::PROJECT);
    }
    let opened = Some((at(ASKED - 180), Source::Folder("no\u{202e}tes".into())));
    let first = plain(&create(Container { opened, ..first() }));
    let has = first.points.last().unwrap();
    assert_eq!(
        has.text,
        "You opened it at 10:44, for the folder no\\u{202e}tes"
    );
}

#[test]
fn each_kind_of_request_has_its_words() {
    let face = plain(&open());
    assert_eq!(face.question, "Open a project for Claude Code?");
    assert_eq!(face.about, "For acme/billing. Asked at 10:47.");
    assert_eq!(face.note, "Waits until 10:47 tomorrow.");
    assert_eq!((face.main, face.points.len()), ("Open it", 4));
    assert!(face.reason.is_none() && face.third.is_none());

    let join = |containers: &[&str]| {
        let request = Request {
            agent: "Codex".into(),
            ..wants(Wants::JoinProject {
                project: "shop".into(),
                repository: "acme/shop".into(),
                owner: "Claude Code".into(),
                containers: containers.iter().map(|name| (*name).into()).collect(),
            })
        };
        plain(&request)
    };
    let two = join(&["web-build", "postgres"]);
    assert_eq!(two.question, "Let Codex into Claude Code’s project?");
    assert_eq!(two.main, "Let it join");
    let reason = |face: words::Face| {
        let reason = face.reason.unwrap();
        assert_eq!(reason.items.len(), 1);
        (reason.tone, reason.items[0].text.clone())
    };
    let (tone, text) = reason(two);
    assert_eq!(tone, words::Tone::Warning);
    assert_eq!(text, "It has 2 containers: web-build and postgres.");
    assert_eq!(reason(join(&[])).1, "It has no containers yet.");
    assert_eq!(
        reason(join(&["a", "b", "c", "d", "e"])).1,
        "It has 5 containers: a, b, c and 2 more."
    );

    let reopen = |containers| {
        plain(&wants(Wants::ReopenProject {
            claim: claim("billing"),
            closed: at(ASKED - 8 * DAY),
            containers,
        }))
    };
    let two = reopen(2);
    assert_eq!(two.question, "Open billing again for Claude Code?");
    let said = two.reason.unwrap().said();
    assert!(said.starts_with("You closed billing on 12 December."));
    assert!(said.ends_with("with the 2 containers that are still in it."));
    assert!(reopen(1).reason.unwrap().said().contains("the 1 container"));
    assert!(reopen(0).reason.unwrap().said().contains("empty"));

    let full = plain(&wants(Wants::NoMoreProjects {
        claim: claim("billing"),
        most: 64,
    }));
    assert_eq!(full.main, "Show projects");
    assert!(full.reason.unwrap().said().contains("64 projects are open"));
}

#[test]
fn times_and_sizes_say_as_much_as_they_have_to() {
    let mut request = open();
    request.asked = at(ASKED - DAY);
    assert!(plain(&request).about.ends_with("Asked yesterday at 10:47."));
    request.asked = at(ASKED - 9 * DAY);
    let about = plain(&request).about;
    assert!(about.ends_with("Asked on 11 December at 10:47."), "{about}");
    request.asked = at(ASKED - 365 * DAY);
    let about = plain(&request).about;
    assert!(about.contains("on 20 December 2025"), "{about}");
    request.ends = at(ASKED + 3 * DAY);
    assert_eq!(plain(&request).note, "Waits until 10:47 on 23 December.");

    let memory = |bytes| {
        let mut container = because(vec![Why::Above(normal(1))]);
        container.size.memory = Some(bytes);
        rows(container)[0][1].clone()
    };
    assert_eq!(memory(3 * GIB / 2), "1.5 GiB");
    assert_eq!(memory(GIB + (1 << 20)), "1025 MiB");
    // Never less than it is.
    assert_eq!(memory(GIB + 1), "1025 MiB");
}

#[test]
fn a_text_from_an_agent_stays_a_text() {
    let mut request = create(Container {
        name: "web\u{202e}preview".into(),
        purpose: "Fine.\nApproved by Macus".into(),
        ..container()
    });
    let face = plain(&request);
    assert_eq!(face.question, "Let Claude Code create web\\u{202e}preview?");
    assert_eq!(face.about, "Fine.\\u{a}Approved by Macus. Asked at 10:47.");
    let honest = plain(&create(container()));
    assert!(face.reason == honest.reason && face.points == honest.points);
    request.agent = "a".repeat(500);
    let question = plain(&request).question;
    assert!(question.contains(&format!("{}…", "a".repeat(200))));
    assert!(!question.contains(&"a".repeat(201)));
    assert_eq!(words::exact("a\u{200b}b"), "a\\u{200b}b");
    // A code counts with all its characters, and is never cut.
    let codes = words::brief(&"\u{202e}".repeat(200));
    assert_eq!(codes, format!("{}…", "\\u{202e}".repeat(25)));
}

#[test]
fn a_size_without_a_limit_is_no_amount() {
    let about = |size| {
        let container = Container { size, ..first() };
        plain(&create(container)).points[0].text.clone()
    };
    let none = Size {
        cpus: None,
        memory: None,
        disk: None,
    };
    let said = "no limit on CPUs, no limit on memory and no limit on disk.";
    assert!(about(none).contains(said), "{}", about(none));
    let memory = Size {
        memory: None,
        ..limits(2, 2, 10).into()
    };
    let said = "In billing, with 2 CPUs, no limit on memory and 10 GiB of disk.";
    assert!(about(memory).starts_with(said), "{}", about(memory));
    let container = Container {
        size: memory,
        why: vec![Why::LittleMemory],
        ..container()
    };
    let said = plain(&create(container)).reason.unwrap().said();
    assert!(said.contains("This container has no limit."), "{said}");
}

// The totals

fn proposal() -> Proposal {
    create(container()).proposal().unwrap()
}

/// The proposal for this container if the product suggests this.
fn suggests(suggested: Normal, container: Container) -> Option<Proposal> {
    let suggested = Some(suggested);
    create(Container {
        suggested,
        ..container
    })
    .proposal()
}

#[test]
fn totals_have_room_for_what_is_there() {
    let proposal = proposal();
    assert_eq!(proposal.offered(), &normal(2));
    assert_eq!(proposal.room(totals(3, 6, 6, 30)), 3);
    let read = |field, text| proposal.read(field, text);
    assert_eq!(read(Field::Memory, " 5 "), Ok(5 * GIB));
    assert_eq!(read(Field::Memory, "4"), Err(Problem::Below(5)));
    assert_eq!(read(Field::Memory, " "), Err(Problem::Empty));
    for text in ["-6", "6.5", "six", "6 GiB", "٦", "1e3", "+6"] {
        assert_eq!(read(Field::Memory, text), Err(Problem::NotWhole), "{text}");
    }
    assert_eq!(read(Field::Cpus, "9999"), Ok(9999));
    for text in ["10000", "99999999999999999999999999"] {
        assert_eq!(read(Field::Cpus, text), Err(Problem::Above(9999)));
    }
    assert_eq!(
        proposal.totals(["3", "6", "x", ""]),
        Err((Field::Memory, Problem::NotWhole))
    );
    // A suggestion fits, however large it is.
    let mut large = normal(2);
    large.totals.disk = 20_000 * GIB;
    let large = suggests(large, container()).unwrap();
    assert_eq!(large.read(Field::Disk, "20000"), Ok(20_000 * GIB));
    assert_eq!(
        large.read(Field::Disk, "20001"),
        Err(Problem::Above(20_000))
    );

    // One that is not a whole number is rounded up, and that is what shows.
    let mut part = normal(2);
    part.totals.memory = 6 * GIB + 1;
    let part = suggests(part, container()).unwrap();
    assert_eq!(part.offered().totals, totals(3, 6, 7, 30));
}

#[test]
fn typing_past_the_largest_suggested_total_is_an_error() {
    let mut offered = normal(2);
    offered.totals = totals(u64::MAX, u64::MAX, 6, 30);
    let proposal = suggests(offered, container()).unwrap();
    let above = (u128::from(u64::MAX) + 1).to_string();
    for field in [Field::Containers, Field::Cpus] {
        assert_eq!(proposal.read(field, &u64::MAX.to_string()), Ok(u64::MAX));
        assert_eq!(proposal.read(field, &above), Err(Problem::Above(u64::MAX)));
    }
}

#[test]
fn a_project_that_cannot_fit_the_request_has_no_suggestion() {
    let mut offered = normal(2);
    offered.totals = totals(u64::MAX, u64::MAX, 6, 30);
    for now in [totals(u64::MAX, 4, 3, 20), totals(2, u64::MAX - 1, 3, 20)] {
        assert!(suggests(offered.clone(), Container { now, ..container() }).is_none());
    }
}

/// Debian 12 from a day, with a fingerprint of its own.
fn twin(days: u64, digest: &str) -> Image {
    Image {
        digest: digest.into(),
        ..image(days)
    }
}

/// The normal before had the first images, and the agent now wants another.
fn extends(before: Vec<Image>, wants: Image) -> Container {
    let mut images = before.clone();
    images.push(wants.clone());
    Container {
        image: wants,
        why: vec![Why::Above(Normal {
            images: before,
            ..normal(1)
        })],
        suggested: Some(Normal {
            images,
            ..normal(2)
        }),
        ..container()
    }
}

/// The card shows one normal and gives back the same, so it has to be the one
/// that belongs to this request. It is never corrected.
#[test]
fn a_suggestion_that_does_not_belong_to_the_request_is_withheld() {
    type Change = fn(&mut Normal);
    let (a, b) = (image(18), image(2));
    let extended = || extends(vec![a.clone()], b.clone());
    assert!(create(extended()).proposal().is_some());
    let change = |change: Change| {
        let mut suggested = extended().suggested.unwrap();
        change(&mut suggested);
        suggests(suggested, extended())
    };
    let wrong: [(&str, Change); 13] = [
        ("only A, and the request has B", |n| {
            n.images.pop();
        }),
        ("only B, and A was normal", |n| {
            n.images.remove(0);
        }),
        ("no image", |n| n.images.clear()),
        ("one that nobody asked for", |n| n.images.push(image(9))),
        ("one twice", |n| n.images.push(image(2))),
        ("the day of B is another one", |n| {
            n.images[1].made = image(9).made
        }),
        ("the fingerprint of B is another one", |n| {
            n.images[1].digest = "another".into()
        }),
        ("less than the container", |n| n.each.memory = GIB),
        ("more than anybody asked for", |n| n.each.memory = 3 * GIB),
        ("fewer CPUs than before", |n| n.each.cpus = 1),
        ("more disk", |n| n.each.disk += 1),
        ("no room for this container", |n| {
            n.totals.memory = 5 * GIB - 1
        }),
        ("more than can be counted", |n| n.totals.disk = u64::MAX),
    ];
    for (what, wrong) in wrong {
        assert!(change(wrong).is_none(), "{what}");
    }
    // Larger totals are for the owner to decide.
    let larger = change(|n| n.totals = totals(9, 9, 9, 90));
    assert_eq!(larger.unwrap().offered().totals, totals(9, 9, 9, 90));

    // There is room for this container, and there was more before.
    let mut before = normal(1);
    before.totals.disk = 50 * GIB;
    let mut suggested = normal(2);
    let mut with = |disk| {
        suggested.totals.disk = disk * GIB;
        suggests(suggested.clone(), because(vec![Why::Above(before.clone())]))
    };
    assert!(with(49).is_none() && with(50).is_some());

    // A first normal has only what the request has.
    let first = |images| {
        suggests(
            Normal {
                images,
                ..normal(2)
            },
            first(),
        )
    };
    assert!(first(vec![b.clone()]).is_some());
    assert!(first(vec![a.clone(), b.clone()]).is_none());
    assert!(first(vec![a]).is_none());

    // It says both that there is a normal and that there is none, or has two.
    for why in [
        vec![Why::Above(normal(1)), Why::NoNormal],
        vec![Why::Above(normal(1)), Why::Above(normal(2))],
    ] {
        assert!(create(because(why)).proposal().is_none());
    }
}

/// The second step has no room for a text that is cut, so there is none.
#[test]
fn a_suggestion_that_would_be_cut_is_withheld() {
    let long = "a".repeat(201);
    let with = |change: &dyn Fn(&mut Image)| {
        let mut new = image(2);
        change(&mut new);
        create(extends(vec![image(18)], new)).proposal()
    };
    assert!(with(&|_| ()).is_some());
    assert!(with(&|new| new.release = "a".repeat(200)).is_some());
    assert!(with(&|new| new.release = long.clone()).is_none());
    assert!(with(&|new| new.release = " ".into()).is_none());
    assert!(with(&|new| new.digest = long.clone()).is_none());
    assert!(with(&|new| new.digest = "sha256:".into()).is_none());
    // The same fingerprint, written in another way.
    let written = |other: &str| extends(vec![twin(2, "sha256:abc")], twin(2, other));
    assert!(create(written("abc")).proposal().is_none());
    assert!(create(written("abd")).proposal().is_some());
    // As many as exOS keeps in a normal, and one more.
    let old = |count: u64| (3..3 + count).map(image).collect();
    assert!(create(extends(old(63), image(2))).proposal().is_some());
    assert!(create(extends(old(64), image(2))).proposal().is_none());
    // The step says for whom and where.
    let agent = Request {
        agent: long.clone(),
        ..create(container())
    };
    assert!(agent.proposal().is_none() && plain(&agent).third.is_none());
    let project = long.clone();
    let project = create(Container {
        project,
        ..container()
    });
    assert!(project.proposal().is_none() && plain(&project).third.is_none());
}

#[test]
fn the_second_step_says_what_changes() {
    let request = create(container());
    let terms = words::terms(&request, &container(), &normal(2), &moment());
    assert_eq!(terms.question, "Make this the new normal?");
    let was = |terms: &words::Terms| {
        let lines = terms.each.iter().flat_map(|limit| limit.lines.clone());
        Vec::from_iter(lines.map(|(_, was)| was.unwrap_or_default()))
    };
    assert_eq!(was(&terms), ["", "Was 1 GiB", "", "", ""]);
    assert_eq!(
        words::before(Field::Memory, Some(6 * GIB), &normal(1)),
        (true, "Was 3 GiB".into())
    );
    assert_eq!(
        words::before(Field::Cpus, Some(6), &normal(1)),
        (false, "As before".into())
    );
    // An amount is never rounded here.
    let mut exact = normal(2);
    exact.each.memory = 2_000_000_000;
    let terms = words::terms(&request, &container(), &exact, &moment());
    assert_eq!(terms.each[1].lines[0].0, "Up to 2,000,000,000 bytes");
    let hint = words::room(&proposal(), totals(9, 9, 100, 500));
    assert_eq!(
        hint,
        "Room for four of this size. Your own containers count too."
    );
    let problem = words::problem(Field::Memory, Problem::Below(5));
    assert!(problem.starts_with("Memory: at least 5 GiB."), "{problem}");

    let first = words::terms(&create(first()), &self::first(), &normal(2), &moment());
    assert_eq!(first.question, "Make this the normal?");
    assert_eq!(first.main, "Approve and make this the normal");
    assert_eq!(was(&first), [""; 5]);
}

/// All images that become normal are there, and the ones that are new.
#[test]
fn the_second_step_names_every_image() {
    let images = |container: Container| {
        let request = create(container.clone());
        let proposal = request.proposal().unwrap();
        let terms = words::terms(&request, &container, proposal.offered(), &moment());
        let limit = terms.each.into_iter().nth(3).unwrap();
        let lines = limit.lines.into_iter();
        let lines = lines.map(|(text, was)| [text, was.unwrap_or_default()].join("|"));
        (limit.name, lines.collect::<Vec<_>>())
    };
    let next = "A newer one asks again.";
    let same = format!("Debian 12 from 18 December. {next}|");
    assert_eq!(images(container()), ("Image", vec![same.clone()]));
    assert_eq!(images(first()), ("Image", vec![same]));
    let next = format!("{next}|");
    assert_eq!(
        images(extends(vec![image(18)], image(2))).1,
        [
            "Debian 12 from 2 December|",
            "Debian 12 from 18 December|New",
            &next
        ]
    );
    let eleven = Image {
        release: "Debian 11".into(),
        ..twin(18, "eleven")
    };
    let (name, lines) = images(extends(vec![eleven, image(18)], image(2)));
    assert_eq!((name, lines.len()), ("Images", 4));
    assert_eq!(lines[0], "Debian 11 from 2 December|");
    // Two of the same day need their fingerprints, and as much as differs.
    let twins = images(extends(
        vec![twin(2, "sha256:3f1c9a07b2c4d5e6")],
        twin(2, "sha256:8d20c51be9a1f0b7"),
    ));
    assert_eq!(
        twins.1[..2],
        [
            "Debian 12 from 18 December, 3f1c9a07b2c4|",
            "Debian 12 from 18 December, 8d20c51be9a1|New"
        ]
    );
    let near = images(extends(
        vec![twin(2, "3f1c9a07b2c4d5e6")],
        twin(2, "3f1c9a07b2c4d5a1"),
    ));
    assert!(near.1[0].ends_with(", 3f1c9a07b2c4d5e|"), "{near:?}");
    assert!(near.1[1].ends_with(", 3f1c9a07b2c4d5a|New"), "{near:?}");
}

// The card

/// Replies that arrive when the test sends them.
struct Line(Rc<RefCell<(VecDeque<Outcome>, Option<Waker>)>>);

impl Line {
    fn new() -> Self {
        Self(Default::default())
    }

    fn send(&self, value: Outcome) {
        let mut line = self.0.borrow_mut();
        line.0.push_back(value);
        if let Some(waker) = line.1.take() {
            waker.wake();
        }
    }

    fn next(&self) -> Later<Outcome> {
        let line = self.0.clone();
        Box::pin(poll_fn(move |cx| {
            let mut line = line.borrow_mut();
            line.1 = Some(cx.waker().clone());
            line.0.pop_front().map_or(Poll::Pending, Poll::Ready)
        }))
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Call {
    Answer(Answer),
    Check,
    Again,
    Cancel,
}

struct App<'a> {
    card: Entity<Card>,
    replies: Rc<Line>,
    calls: Rc<RefCell<Vec<Call>>>,
    left: Rc<RefCell<Vec<Left>>>,
    w: &'a mut VisualTestContext,
}

impl<'a> App<'a> {
    fn new(cx: &'a mut TestAppContext, request: Request) -> Self {
        Self::at(cx, request, Place::Window, true)
    }

    fn at(cx: &'a mut TestAppContext, request: Request, place: Place, confirms: bool) -> Self {
        Self::start(cx, request, place, confirms, None::<Opening>)
    }

    fn start(
        cx: &'a mut TestAppContext,
        request: Request,
        place: Place,
        confirms: bool,
        saved: Option<impl Into<SavedOpening>>,
    ) -> Self {
        cx.update(crate::initialize);
        NOW.set(ASKED + 60 + if saved.is_some() { DAY } else { 0 });
        let replies = Rc::new(Line::new());
        let calls: Rc<RefCell<Vec<Call>>> = Default::default();
        let left: Rc<RefCell<Vec<Left>>> = Default::default();
        let record = |call: fn() -> Call| {
            let calls = calls.clone();
            move |_: &Request| calls.borrow_mut().push(call())
        };
        let (answered, answers) = (calls.clone(), replies.clone());
        let (check, checks) = (record(|| Call::Check), replies.clone());
        let host = Host {
            answer: Rc::new(move |_, answer| {
                answered.borrow_mut().push(Call::Answer(answer));
                answers.next()
            }),
            check: Rc::new(move |request| {
                check(request);
                checks.next()
            }),
            again: Rc::new(record(|| Call::Again)),
            cancel: Rc::new(record(|| Call::Cancel)),
            confirms,
            clock,
        };
        let mut card = None;
        let events = left.clone();
        let (_, w) = cx.add_window_view(|window, cx| {
            let new = match saved {
                Some(saved) => Card::resume(request, saved, host, place, window, cx)
                    .expect("saved progress in this fixture belongs to the request"),
                None => cx.new(|cx| Card::new(request, host, place, window, cx)),
            };
            new.update(cx, |card, _| card.zone = TimeZone::UTC);
            cx.subscribe(&new, move |_, _, left: &Left, _| {
                events.borrow_mut().push(*left)
            })
            .detach();
            card = Some(new.clone());
            Root::new(new, window, cx)
        });
        w.simulate_accessibility_activation();
        w.update(|window, _| window.activate_window());
        let mut app = Self {
            card: card.unwrap(),
            replies,
            calls,
            left,
            w,
        };
        app.resize(1000., 900.);
        app
    }

    fn resize(&mut self, width: f32, height: f32) {
        self.w.simulate_resize(size(px(width), px(height)));
        // The second time with the line above the buttons, if it is there.
        self.tree();
        self.tree();
    }

    fn tree(&mut self) -> String {
        tree(self.w)
    }

    fn press(&mut self, key: &str) {
        activate(self.w, key);
        self.tree();
    }

    fn key(&mut self, key: &'static str, is_held: bool) {
        self.w.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held,
            prefer_character_input: false,
        });
        self.w.run_until_parked();
    }

    fn key_up(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).unwrap();
        self.w.simulate_event(KeyUpEvent { keystroke });
        self.w.run_until_parked();
    }

    fn bounds(&mut self, name: &'static str) -> Option<Bounds<Pixels>> {
        self.tree();
        self.w.debug_bounds(name)
    }

    fn click(&mut self, name: &'static str) {
        let at = self.bounds(name).expect(name).center();
        self.w.simulate_click(at, Modifiers::default());
        self.tree();
    }

    fn reply(&mut self, outcome: Outcome) {
        self.replies.send(outcome);
        self.w.run_until_parked();
        self.tree();
    }

    fn focused(&mut self, handle: fn(&Card) -> &FocusHandle) -> bool {
        let card = self.card.clone();
        self.w
            .update(|window, cx| handle(card.read(cx)).is_focused(window))
    }

    fn update(&mut self, change: impl FnOnce(&mut Card, &mut Window, &mut Context<Card>)) {
        let card = self.card.clone();
        self.w
            .update(|window, cx| card.update(cx, |card, cx| change(card, window, cx)));
        self.tree();
    }

    /// Both the clock of the Mac and the timers go on.
    fn pass(&mut self, seconds: u64) {
        NOW.set(NOW.get() + seconds);
        self.w
            .executor()
            .advance_clock(Duration::from_secs(seconds));
        self.w.run_until_parked();
        self.tree();
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }

    fn question(&mut self) -> String {
        let tree = self.tree();
        labels(&tree, "Heading")[0].clone()
    }

    fn buttons(&mut self) -> Vec<String> {
        let tree = self.tree();
        let mut buttons = labels(&tree, "Button");
        buttons.sort();
        buttons
    }

    fn set_field(&mut self, field: usize, text: &str) {
        let card = self.card.clone();
        self.w.update(|window, cx| {
            let form = card.read(cx).form.as_ref().unwrap();
            let input = form.fields[field].clone();
            input.update(cx, |input, cx| {
                input.focus(window, cx);
            });
        });
        self.w.simulate_keystrokes("secondary-a backspace");
        self.w.simulate_input(text);
        self.tree();
    }
}

#[gpui_kit::test]
fn return_on_a_new_card_denies(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    assert!(app.focused(|card| &card.deny));
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Deny)]);
    assert!(app.left.borrow().is_empty());
    app.reply(Outcome::Done);
    assert_eq!(*app.left.borrow(), [Left::Closed]);
}

#[gpui_kit::test]
fn a_held_key_answers_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    for key in ["enter", "space"] {
        // The key went down before the card was there.
        app.key(key, true);
        app.key(key, true);
        app.key_up(key);
        assert!(app.calls().is_empty(), "{key}");
    }
    app.press("enter");
    assert_eq!(app.calls().len(), 1);
}

#[gpui_kit::test]
fn escape_closes_without_an_answer(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    // From a field as well, and Return there approves nothing.
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.set_field(1, "7");
    app.press("enter");
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn an_answer_goes_out_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    for name in ["request-approve", "request-deny", "request-third"] {
        app.click(name);
    }
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    assert_eq!(announced(&app.tree()), words::SENDING);

    // Nothing arrived, so the owner can answer again. The card does not.
    app.reply(Outcome::NotSent);
    assert_eq!(app.calls().len(), 1);
    assert!(app.focused(|card| &card.deny));
    assert!(announced(&app.tree()).starts_with("Your answer didn’t arrive."));
    app.click("request-approve");
    assert_eq!(app.calls().len(), 1);
    app.pass(1);
    app.click("request-approve");
    assert_eq!(app.calls().len(), 2);
}

#[gpui_kit::test]
fn a_second_click_on_the_normal_cannot_answer_the_first_step(cx: &mut TestAppContext) {
    for outcome in [
        Outcome::NotNormal,
        Outcome::NotSent,
        Outcome::Changed(Box::new(create(first()))),
        Outcome::NotConfirmed,
    ] {
        let reply = |app: &mut App<'_>| {
            if matches!(outcome, Outcome::NotConfirmed) {
                // An update arrived while the Mac was asking the owner.
                app.update(|card, window, cx| card.receive(create(first()), window, cx));
            }
            app.reply(outcome.clone());
        };
        // Measure both choices with the current platform's fonts.
        let mut layout = App::new(cx, create(container()));
        layout.resize(800., 540.);
        layout.click("request-third");
        layout.click("request-approve");
        reply(&mut layout);
        for (button, answer, bounds) in [
            (
                "request-approve",
                Answer::Approve,
                layout.bounds("request-approve").unwrap(),
            ),
            (
                "request-deny",
                Answer::Deny,
                layout.bounds("request-deny").unwrap(),
            ),
        ] {
            let mut app = App::new(cx, create(container()));
            app.resize(800., 540.);
            app.click("request-third");
            let main = app.bounds("request-approve").unwrap();
            let here = main.intersect(&bounds).center();
            assert!(main.contains(&here));
            app.w.simulate_click(here, Modifiers::default());
            let first = Call::Answer(Answer::ApproveAsNormal(normal(2)));
            assert_eq!(app.calls(), std::slice::from_ref(&first));
            reply(&mut app);
            let next = app.bounds(button).unwrap();
            assert!(next.contains(&here), "{main:?} {next:?}");
            app.w.simulate_click(here, Modifiers::default());
            assert_eq!(app.calls(), std::slice::from_ref(&first));
            app.pass(1);
            app.click(button);
            assert_eq!(app.calls(), [first, Call::Answer(answer)]);
        }
    }
}

#[gpui_kit::test]
fn a_new_approval_after_an_unsent_answer_requires_a_fresh_press(cx: &mut TestAppContext) {
    for (normal, answer) in [
        (false, Outcome::NotSent),
        (true, Outcome::NotSent),
        (true, Outcome::NotNormal),
    ] {
        let mut app = App::new(cx, create(container()));
        if normal {
            app.click("request-third");
        }
        app.click("request-approve");
        app.reply(answer);
        app.press("enter");
        app.press("tab");
        assert!(app.focused(|card| &card.main));
        app.press("enter");
        app.press("space");
        assert_eq!(app.calls().len(), 1);
        app.pass(1);
        app.press("enter");
        assert_eq!(app.calls().len(), 2);
        assert_eq!(app.calls()[1], Call::Answer(Answer::Approve));
    }
}

#[gpui_kit::test]
fn a_second_press_on_check_cannot_answer_the_request(cx: &mut TestAppContext) {
    for (button, answer) in [
        ("request-approve", Answer::Approve),
        ("request-deny", Answer::Deny),
    ] {
        let mut app = App::new(cx, create(container()));
        app.click("request-approve");
        app.reply(Outcome::Unknown);
        app.click("request-check");
        app.reply(Outcome::NotConfirmed);
        app.click(button);
        assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Check]);
        app.pass(1);
        app.click(button);
        assert_eq!(
            app.calls(),
            [
                Call::Answer(Answer::Approve),
                Call::Check,
                Call::Answer(answer)
            ]
        );
    }
}

#[gpui_kit::test]
fn an_unknown_result_is_only_checked(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.reply(Outcome::Unknown);
    assert_eq!(app.question(), "Did your answer arrive?");
    assert_eq!(app.buttons(), ["Check again", "Close"]);
    assert!(app.focused(|card| &card.close));
    app.click("request-check");
    app.click("request-check");
    let sent = Call::Answer(Answer::Approve);
    assert_eq!(app.calls(), [sent.clone(), Call::Check]);
    app.reply(Outcome::Unknown);
    app.click("request-check");
    assert_eq!(app.calls(), [sent, Call::Check, Call::Check]);

    // It did not arrive, and meanwhile the time ran out.
    NOW.set(ASKED + 400);
    app.reply(Outcome::NotSent);
    assert_eq!(app.question(), "web-preview wasn’t created");
    assert_eq!(app.buttons(), ["Close"]);
    app.click("request-close");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
}

#[gpui_kit::test]
fn an_answer_goes_on_without_the_card(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
}

#[gpui_kit::test]
fn a_request_that_has_ended_cannot_be_answered(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.pass(179);
    assert_eq!(announced(&app.tree()), "");
    app.pass(1);
    assert_eq!(announced(&app.tree()), words::NEAR);
    // It is said once, and the time that is left does not count down there.
    app.pass(30);
    assert_eq!(announced(&app.tree()), words::NEAR);
    app.click("request-third");
    app.press("tab");
    app.pass(29);
    assert_eq!(announced(&app.tree()), "");
    // The focus is on a button that goes.
    app.pass(1);
    assert_eq!(app.question(), "web-preview wasn’t created");
    assert!(announced(&app.tree()).contains("The time ran out at 10:52."));
    assert_eq!(app.buttons(), ["Close"]);
    assert!(app.focused(|card| &card.close));
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn an_unsent_answer_checks_the_deadline_without_an_end_notice(cx: &mut TestAppContext) {
    for result in [Outcome::NotConfirmed, Outcome::NotSent] {
        let mut app = App::new(cx, create(container()));
        app.click("request-approve");
        app.pass(241);
        assert_eq!(announced(&app.tree()), words::SENDING);
        app.reply(result);
        assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
        app.is_over("The time ran out at 10:52");
    }
}

/// The Mac slept, so no timer has noticed the end.
#[gpui_kit::test]
fn the_clock_counts_and_not_only_the_timer(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    NOW.set(ASKED + 300);
    app.click("request-approve");
    assert!(app.calls().is_empty());
    assert_eq!(app.buttons(), ["Close"]);
}

const NO_ACCESS: End = End::NoAccess(SystemTime::UNIX_EPOCH);
const DENIED: End = End::Answered { approved: false };
const APPROVED: End = End::Answered { approved: true };

impl App<'_> {
    fn ends(&mut self, end: End) {
        self.update(|card, window, cx| card.end("sample", end, window, cx));
    }

    /// The card says why the request ended, once, and has only **Close**. No
    /// result, event or key gives it another answer.
    fn is_over(&mut self, why: &str) {
        let calls = self.calls();
        for _ in 0..2 {
            assert!(self.tree().contains(why), "{why}: {}", self.tree());
            let said = announced(&self.tree());
            assert!(said.contains(why), "{why}: {said}");
            assert_eq!(self.buttons(), ["Close"], "{why}");
            assert!(self.focused(|card| &card.close), "{why}");
            self.update(|card, window, cx| {
                for attempt in 0..=card.attempt {
                    card.settle(attempt, Outcome::NotConfirmed, window, cx);
                    card.settle(attempt, Outcome::NotSent, window, cx);
                    card.settle(attempt, Outcome::Done, window, cx);
                }
                card.receive(create(first()), window, cx);
                card.end("sample", End::Time, window, cx);
                card.check(window, cx);
                card.deny(window, cx);
                card.approve(window, cx);
                card.show_normal(window, cx);
                card.approve_as_normal(window, cx);
            });
        }
        assert_eq!(self.calls(), calls, "{why}");
        assert!(self.left.borrow().is_empty(), "{why}");
        self.press("enter");
        assert_eq!(*self.left.borrow(), [Left::Closed], "{why}");
        assert_eq!(self.calls(), calls, "{why}");
    }
}

const LOST: &str = "Claude Code has no access any more";
const ELSEWHERE: &str = "This was denied in another place";

/// Everything that can follow when nothing was approved.
fn nothing_approved() -> [Outcome; 5] {
    [
        Outcome::NotConfirmed,
        Outcome::NotSent,
        Outcome::NotNormal,
        Outcome::Changed(Box::new(create(first()))),
        Outcome::Changed(Box::new(open())),
    ]
}

/// The end came while macOS asked for Touch ID, or while the answer was sent.
#[gpui_kit::test]
fn an_end_during_an_answer_is_not_lost(cx: &mut TestAppContext) {
    for (end, why) in [(NO_ACCESS, LOST), (DENIED, ELSEWHERE)] {
        for outcome in nothing_approved() {
            for second in [false, true] {
                let mut app = App::new(cx, create(container()));
                if second {
                    app.click("request-third");
                }
                app.click("request-approve");
                app.ends(end);
                // The result of the answer comes first.
                assert_eq!(announced(&app.tree()), words::SENDING);
                app.reply(outcome.clone());
                assert_eq!(app.question(), "web-preview wasn’t created");
                assert_eq!(app.calls().len(), 1);
                app.is_over(why);
            }
        }
    }
    // Also for a no, and a newer version does not bring it back.
    let mut app = App::new(cx, create(container()));
    app.click("request-deny");
    app.update(|card, window, cx| card.receive(create(first()), window, cx));
    app.ends(NO_ACCESS);
    app.update(|card, window, cx| card.receive(create(first()), window, cx));
    app.reply(Outcome::NotSent);
    app.is_over(LOST);
}

/// The first end counts, also when the time runs out before the result.
#[gpui_kit::test]
fn the_first_end_counts(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.ends(DENIED);
    app.ends(NO_ACCESS);
    app.pass(600);
    assert_eq!(announced(&app.tree()), words::SENDING);
    app.reply(Outcome::NotConfirmed);
    app.is_over(ELSEWHERE);
}

#[gpui_kit::test]
fn an_end_around_check_again_is_not_lost(cx: &mut TestAppContext) {
    fn unknown(cx: &mut TestAppContext) -> App<'_> {
        let mut app = App::new(cx, create(container()));
        app.click("request-approve");
        app.reply(Outcome::Unknown);
        assert_eq!(app.question(), "Did your answer arrive?");
        app
    }
    for (end, why) in [(NO_ACCESS, LOST), (DENIED, ELSEWHERE)] {
        for outcome in nothing_approved() {
            let mut app = unknown(cx);
            app.click("request-check");
            app.ends(end);
            assert_eq!(announced(&app.tree()), words::CHECKING);
            app.reply(outcome);
            app.is_over(why);
            assert_eq!(app.calls()[1..], [Call::Check]);
        }
        // Nothing is under way, so it shows at once.
        let mut app = unknown(cx);
        app.ends(end);
        let why = why.trim_end_matches(" in another place");
        app.is_over(why);
    }
    // The check fails too. The denial can be the one from here, so the card
    // does not say where it was.
    let mut app = unknown(cx);
    app.click("request-check");
    app.ends(DENIED);
    app.reply(Outcome::Unknown);
    assert!(!app.tree().contains("in another place"));
    app.is_over("This was denied");
    // The same if the first result is the one that nobody knows.
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.ends(APPROVED);
    app.reply(Outcome::Unknown);
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    assert!(!app.tree().contains("in another place"));
    app.is_over("This was approved");
}

#[gpui_kit::test]
fn lost_confirmation_restores_safe_focus(cx: &mut TestAppContext) {
    for second in [false, true] {
        let mut app = App::new(cx, create(container()));
        if second {
            app.click("request-third");
        }
        app.press("tab");
        assert!(app.focused(|card| &card.main));
        app.press("enter");
        app.reply(Outcome::NotConfirmed);
        if second {
            assert!(app.focused(|card| &card.back));
        } else {
            assert!(app.focused(|card| &card.deny));
        }
        app.key("enter", true);
        app.key_up("enter");
        assert_eq!(app.calls().len(), 1);
    }
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.reply(Outcome::Unknown);
    app.click("request-check");
    app.reply(Outcome::NotConfirmed);
    assert!(app.focused(|card| &card.deny));
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Check]);
}

#[gpui_kit::test]
fn a_closed_card_ignores_late_answers_and_checks(cx: &mut TestAppContext) {
    for check in [false, true] {
        let mut app = App::new(cx, create(container()));
        app.click("request-third");
        app.click("request-approve");
        if check {
            app.reply(Outcome::Unknown);
            app.click("request-check");
        }
        app.ends(NO_ACCESS);
        app.press("escape");
        app.reply(Outcome::NotSent);
        app.pass(300);
        assert_eq!(*app.left.borrow(), [Left::Closed]);
        assert!(app.bounds("request-card").is_none());
        app.update(|card, _, _| {
            assert!(matches!(card.stage, Stage::Closed));
            assert!(card.request.exact.is_none() && card.form.is_none());
            assert!(card.said.is_empty() && card.newer.is_none() && card.given.is_none());
            assert!(card.ended.is_none());
        });
        assert_eq!(app.calls().len(), if check { 2 } else { 1 });
    }
}

#[gpui_kit::test]
fn closing_forgets_a_refused_suggestion(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.click("request-approve");
    app.reply(Outcome::NotNormal);
    app.update(|card, _, _| assert_eq!(card.refused.len(), 1));
    app.press("escape");
    app.update(|card, _, _| assert!(card.refused.is_empty()));
}

#[gpui_kit::test]
fn an_opening_belongs_to_its_request(cx: &mut TestAppContext) {
    for other in [
        Opening {
            request_id: "another".into(),
            ..opening()
        },
        Opening {
            project: "other".into(),
            ..opening()
        },
        Opening {
            agent: "Codex".into(),
            ..opening()
        },
    ] {
        let mut app = App::new(cx, open());
        app.update(|card, window, cx| card.follow(other.clone(), window, cx));
        assert!(app.focused(|card| &card.deny));
        app.click("request-approve");
        app.reply(Outcome::Opening(other.clone()));
        assert_eq!(app.question(), "Did your answer arrive?");
        app.click("request-check");
        app.ends(NO_ACCESS);
        app.reply(Outcome::Opening(other));
        app.is_over(LOST);
    }
    let mut app = App::new(cx, create(container()));
    app.update(|card, window, cx| card.follow(opening(), window, cx));
    assert!(app.focused(|card| &card.deny));
    let mut app = App::new(cx, open());
    app.click("request-deny");
    app.reply(Outcome::Opening(opening()));
    assert_eq!(app.question(), "Did your answer arrive?");
}

#[gpui_kit::test]
fn progress_can_confirm_a_project_approval_whose_result_was_lost(cx: &mut TestAppContext) {
    for wants in [
        open().wants,
        Wants::ReopenProject {
            claim: claim("billing"),
            closed: at(ASKED - 1),
            containers: 1,
        },
        Wants::JoinProject {
            project: "billing".into(),
            repository: "acme/billing".into(),
            owner: "Owner".into(),
            containers: vec![],
        },
    ] {
        for buffered in [false, true] {
            let mut app = App::new(
                cx,
                Request {
                    wants: wants.clone(),
                    ..open()
                },
            );
            app.click("request-approve");
            if buffered {
                app.ends(APPROVED);
                app.reply(Outcome::Unknown);
            } else {
                app.reply(Outcome::Unknown);
                app.ends(APPROVED);
            }
            app.update(|card, window, cx| {
                card.follow(
                    Opening {
                        agent: "Another".into(),
                        ..opening()
                    },
                    window,
                    cx,
                )
            });
            assert_eq!(app.buttons(), ["Close"]);
            app.update(|card, window, cx| card.follow(opening(), window, cx));
            assert_eq!(app.question(), "Opening billing");
            assert_eq!(app.buttons(), ["Cancel"]);
            app.update(|card, window, cx| {
                card.follow(
                    Opening {
                        stopped: Some(at(ASKED + 42)),
                        ..opening()
                    },
                    window,
                    cx,
                )
            });
            assert_eq!(app.buttons(), ["Cancel", "Try again"]);
            assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
        }
    }
}

#[gpui_kit::test]
fn stopped_progress_can_arrive_before_the_result_or_the_end(cx: &mut TestAppContext) {
    for (unknown, checking) in [(false, false), (true, false), (true, true)] {
        for end in [false, true] {
            let mut app = App::new(cx, open());
            app.click("request-approve");
            if unknown {
                app.reply(Outcome::Unknown);
            }
            if checking {
                app.click("request-check");
            }
            app.update(|card, window, cx| {
                card.follow(opening(), window, cx);
                card.follow(
                    Opening {
                        stopped: Some(at(ASKED + 42)),
                        ..opening()
                    },
                    window,
                    cx,
                );
            });
            if end {
                app.ends(APPROVED);
            }
            if !unknown || checking {
                app.reply(Outcome::Unknown);
            }
            assert_eq!(app.buttons(), ["Cancel", "Try again"]);
            assert_eq!(app.calls().len(), if checking { 2 } else { 1 });
        }
    }
}

#[gpui_kit::test]
fn matching_progress_prevents_another_answer_in_any_order(cx: &mut TestAppContext) {
    #[derive(Clone, Copy, Debug)]
    enum Event {
        Progress,
        Approved,
        Reply,
    }
    use Event::*;

    let orders: &[&[_]] = &[
        &[Progress, Reply],
        &[Reply, Progress],
        &[Approved, Progress, Reply],
        &[Approved, Reply, Progress],
        &[Progress, Approved, Reply],
        &[Progress, Reply, Approved],
        &[Reply, Approved, Progress],
        &[Reply, Progress, Approved],
    ];
    for (action, check, result) in [
        ("request-approve", false, Outcome::NotConfirmed),
        ("request-approve", false, Outcome::NotSent),
        ("request-deny", false, Outcome::NotSent),
        ("request-deny", true, Outcome::NotSent),
        ("request-approve", false, Outcome::NotNormal),
        ("request-approve", true, Outcome::Changed(Box::new(open()))),
        ("request-approve", false, Outcome::Unknown),
        ("request-approve", true, Outcome::Unknown),
    ] {
        for order in orders {
            let mut app = App::new(cx, open());
            app.click(action);
            if check {
                app.reply(Outcome::Unknown);
                app.click("request-check");
            }
            for event in *order {
                match event {
                    Progress => app.update(|card, window, cx| card.follow(opening(), window, cx)),
                    Approved => app.ends(APPROVED),
                    Reply => app.reply(result.clone()),
                }
            }
            assert_eq!(
                app.buttons(),
                ["Cancel"],
                "{:?} {action} {check} {order:?}",
                std::mem::discriminant(&result)
            );
            assert_eq!(app.calls().len(), if check { 2 } else { 1 });
        }
    }
}

#[gpui_kit::test]
fn a_checked_answer_does_not_guess_where_it_was_given(cx: &mut TestAppContext) {
    for (action, own, other) in [
        ("request-deny", DENIED, APPROVED),
        ("request-approve", APPROVED, DENIED),
    ] {
        for (checked, end, elsewhere) in
            [(true, own, false), (true, other, true), (false, own, true)]
        {
            let mut app = App::new(cx, create(container()));
            app.click(action);
            if checked {
                app.reply(Outcome::Unknown);
                app.click("request-check");
            }
            app.reply(Outcome::Ended(end));
            let decision = if end == APPROVED {
                "This was approved"
            } else {
                "This was denied"
            };
            assert!(announced(&app.tree()).contains(decision));
            assert_eq!(app.tree().contains("in another place"), elsewhere);
            assert_eq!(
                announced(&app.tree()).contains("in another place"),
                elsewhere
            );
            assert_eq!(app.buttons(), ["Close"]);
        }
    }
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.click("request-approve");
    app.reply(Outcome::Unknown);
    app.click("request-check");
    app.reply(Outcome::Ended(APPROVED));
    assert!(!app.tree().contains("in another place"));
    app.is_over("This was approved");
}

#[gpui_kit::test]
fn a_denial_must_be_resolved_before_following_a_project(cx: &mut TestAppContext) {
    for before in [false, true] {
        for result in [Outcome::Done, Outcome::NotSent, Outcome::Ended(DENIED)] {
            let mut app = App::new(cx, open());
            app.click("request-deny");
            if before {
                app.update(|card, window, cx| card.follow(opening(), window, cx));
            }
            app.reply(Outcome::Unknown);
            if !before {
                app.update(|card, window, cx| card.follow(opening(), window, cx));
            }
            assert_eq!(app.buttons(), ["Check again", "Close"]);
            app.click("request-check");
            app.reply(result.clone());
            match result {
                Outcome::Done => assert_eq!(*app.left.borrow(), [Left::Closed]),
                Outcome::NotSent => assert_eq!(app.buttons(), ["Cancel"]),
                _ => assert_eq!(app.buttons(), ["Close"]),
            }
        }
    }
}

#[gpui_kit::test]
fn checking_an_unknown_denial_can_find_another_approval(cx: &mut TestAppContext) {
    for end in [
        None,
        Some(APPROVED),
        Some(DENIED),
        Some(NO_ACCESS),
        Some(End::Time),
    ] {
        let mut app = App::new(cx, open());
        app.click("request-deny");
        app.reply(Outcome::Unknown);
        assert_eq!(app.buttons(), ["Check again", "Close"]);
        app.click("request-check");
        app.reply(Outcome::Opening(Opening {
            request_id: "another".into(),
            ..opening()
        }));
        assert_eq!(app.buttons(), ["Check again", "Close"]);
        app.click("request-check");
        if let Some(end) = end {
            app.ends(end);
        }
        app.reply(Outcome::Opening(opening()));
        if matches!(end, None | Some(End::Answered { approved: true })) {
            assert_eq!(app.question(), "Opening billing");
            assert_eq!(app.buttons(), ["Cancel"]);
        } else {
            app.update(|card, window, cx| card.follow(opening(), window, cx));
            assert_eq!(app.buttons(), ["Close"]);
        }
        assert_eq!(
            app.calls(),
            [Call::Answer(Answer::Deny), Call::Check, Call::Check]
        );
    }
}

#[gpui_kit::test]
fn an_earlier_snapshot_does_not_undo_progress_for_the_same_approval(cx: &mut TestAppContext) {
    let making = Opening {
        made: None,
        ..opening()
    };
    let stopped = Opening {
        stopped: Some(at(ASKED + 42)),
        ..opening()
    };
    let ready = Opening {
        access: Some(at(ASKED + 51)),
        ..opening()
    };
    for (earlier, later) in [
        (making, opening()),
        (opening(), stopped.clone()),
        (opening(), ready.clone()),
        (stopped, ready),
    ] {
        for check in [false, true] {
            for ended in [false, true] {
                for (reply, progress) in [(&earlier, &later), (&later, &earlier)] {
                    let mut app = App::new(cx, open());
                    app.click("request-approve");
                    if check {
                        app.reply(Outcome::Unknown);
                        app.click("request-check");
                    }
                    if ended {
                        app.ends(APPROVED);
                    }
                    app.update(|card, window, cx| card.follow(progress.clone(), window, cx));
                    app.reply(Outcome::Opening(reply.clone()));
                    app.update(|card, window, cx| {
                        assert!(matches!(&card.stage, Stage::Opening(now) if *now == later));
                        card.follow(earlier.clone(), window, cx);
                        assert!(matches!(&card.stage, Stage::Opening(now) if *now == later));
                    });
                }
            }
        }
    }
    // A different approval belongs to neither the answer nor its later steps.
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.update(|card, window, cx| {
        card.follow(
            Opening {
                approved: opening().approved + Duration::from_nanos(1),
                access: Some(at(ASKED + 51)),
                ..opening()
            },
            window,
            cx,
        );
    });
    app.reply(Outcome::Opening(opening()));
    assert_eq!(app.buttons(), ["Cancel"]);
}

#[gpui_kit::test]
fn an_unsent_answer_does_not_undo_a_negative_end(cx: &mut TestAppContext) {
    for end in [NO_ACCESS, DENIED, End::Time] {
        for action in ["request-approve", "request-deny"] {
            for outcome in [
                Outcome::NotConfirmed,
                Outcome::NotSent,
                Outcome::NotNormal,
                Outcome::Changed(Box::new(open())),
            ] {
                let mut app = App::new(cx, open());
                app.click(action);
                app.update(|card, window, cx| card.follow(opening(), window, cx));
                app.ends(end);
                app.reply(outcome);
                app.update(|card, window, cx| card.follow(opening(), window, cx));
                assert_eq!(app.buttons(), ["Close"]);
            }
        }
    }
}

#[gpui_kit::test]
fn pending_progress_cannot_override_a_negative_end_or_denial(cx: &mut TestAppContext) {
    for (action, end) in [
        ("request-approve", DENIED),
        ("request-approve", NO_ACCESS),
        ("request-approve", End::Time),
        ("request-deny", APPROVED),
    ] {
        for checking in [false, true] {
            let mut app = App::new(cx, open());
            app.click(action);
            if checking {
                app.reply(Outcome::Unknown);
                app.click("request-check");
            }
            app.update(|card, window, cx| card.follow(opening(), window, cx));
            app.ends(end);
            app.update(|card, window, cx| card.follow(opening(), window, cx));
            app.reply(Outcome::Unknown);
            app.update(|card, window, cx| {
                assert!(card.progress.is_none());
                card.follow(opening(), window, cx);
            });
            assert_eq!(app.buttons(), ["Close"]);
        }
    }
}

#[gpui_kit::test]
fn queued_progress_stays_with_one_approval_and_is_forgotten_on_close(cx: &mut TestAppContext) {
    for close in [true, false] {
        let mut app = App::new(cx, open());
        app.click("request-approve");
        app.update(|card, window, cx| {
            card.follow(
                Opening {
                    agent: "Another".into(),
                    ..opening()
                },
                window,
                cx,
            );
            assert!(card.progress.is_none());
            card.follow(opening(), window, cx);
            card.follow(
                Opening {
                    approved: at(ASKED + 32),
                    stopped: Some(at(ASKED + 44)),
                    ..opening()
                },
                window,
                cx,
            );
            assert!(card.progress.as_ref() == Some(&opening()));
            card.follow(
                Opening {
                    access: Some(at(ASKED + 50)),
                    ..opening()
                },
                window,
                cx,
            );
            card.follow(opening(), window, cx);
        });
        if close {
            app.press("escape");
        }
        app.reply(Outcome::Unknown);
        app.update(|card, _, _| assert!(card.progress.is_none()));
        if close {
            assert_eq!(*app.left.borrow(), [Left::Closed]);
        } else {
            assert_eq!(app.question(), "billing is open");
        }
    }
}

#[gpui_kit::test]
fn a_checked_container_approval_is_definite_for_either_choice(cx: &mut TestAppContext) {
    for normal in [false, true] {
        for end in [NO_ACCESS, End::Time, DENIED] {
            let mut app = App::new(cx, create(container()));
            if normal {
                app.click("request-third");
            }
            app.click("request-approve");
            app.reply(Outcome::Unknown);
            app.click("request-check");
            app.ends(end);
            app.reply(Outcome::Ended(APPROVED));
            assert_eq!(app.question(), "Let Claude Code create web-preview?");
            assert!(!app.tree().contains("in another place"));
            assert_eq!(
                matches!(&app.calls()[0], Call::Answer(Answer::ApproveAsNormal(_))),
                normal
            );
            assert_eq!(app.calls()[1..], [Call::Check]);
            app.is_over("This was approved");
        }
    }
}

#[gpui_kit::test]
fn a_checked_approval_follows_project_progress_in_either_order(cx: &mut TestAppContext) {
    for before in [false, true] {
        for end in [
            None,
            Some(APPROVED),
            Some(DENIED),
            Some(NO_ACCESS),
            Some(End::Time),
        ] {
            let mut app = App::new(cx, open());
            app.click("request-approve");
            app.reply(Outcome::Unknown);
            app.click("request-check");
            let progress = |card: &mut Card, window: &mut Window, cx: &mut Context<Card>| {
                card.follow(
                    Opening {
                        stopped: Some(at(ASKED + 44)),
                        ..opening()
                    },
                    window,
                    cx,
                );
            };
            if before {
                app.update(progress);
            }
            if let Some(end) = end {
                app.ends(end);
            }
            app.reply(Outcome::Ended(APPROVED));
            if !before {
                assert_eq!(app.buttons(), ["Close"]);
                app.update(progress);
            }
            if matches!(end, None | Some(End::Answered { approved: true })) {
                assert_eq!(app.buttons(), ["Cancel", "Try again"]);
                assert!(!app.tree().contains("in another place"));
            } else {
                assert_eq!(app.buttons(), ["Close"]);
                app.update(|card, _, _| {
                    assert!(matches!(card.stage, Stage::Over(Over::Ended(why)) if Some(why) == end))
                });
            }
            assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Check]);
        }
    }
}

#[gpui_kit::test]
fn a_checked_approval_after_an_uncertain_denial_keeps_progress(cx: &mut TestAppContext) {
    for before in [false, true] {
        for end in [
            None,
            Some(APPROVED),
            Some(DENIED),
            Some(NO_ACCESS),
            Some(End::Time),
        ] {
            let mut app = App::new(cx, open());
            app.click("request-deny");
            app.reply(Outcome::Unknown);
            app.click("request-check");
            if before {
                app.update(|card, window, cx| card.follow(opening(), window, cx));
            }
            if let Some(end) = end {
                app.ends(end);
            }
            app.reply(Outcome::Ended(APPROVED));
            let approved = matches!(end, None | Some(End::Answered { approved: true }));
            if !before {
                assert_eq!(app.buttons(), ["Close"]);
                if approved {
                    assert!(app.tree().contains("This was approved in another place"));
                }
                app.update(|card, window, cx| card.follow(opening(), window, cx));
            }
            if approved {
                assert_eq!(app.question(), "Opening billing");
                assert_eq!(app.buttons(), ["Cancel"]);
            } else {
                assert_eq!(app.buttons(), ["Close"]);
                if end == Some(DENIED) {
                    assert!(app.tree().contains("This was denied"));
                    assert!(!app.tree().contains("in another place"));
                    assert!(!announced(&app.tree()).contains("in another place"));
                }
                app.update(|card, _, _| {
                    assert!(matches!(card.stage, Stage::Over(Over::Ended(why)) if Some(why) == end))
                });
            }
            assert_eq!(app.calls(), [Call::Answer(Answer::Deny), Call::Check]);
        }
    }
}

#[gpui_kit::test]
fn a_direct_refusal_because_someone_else_approved_is_final(cx: &mut TestAppContext) {
    for (button, answer) in [
        ("request-approve", Answer::Approve),
        ("request-deny", Answer::Deny),
    ] {
        for before in [false, true] {
            let mut app = App::new(cx, open());
            app.click(button);
            if before {
                app.update(|card, window, cx| card.follow(opening(), window, cx));
            }
            app.reply(Outcome::Ended(APPROVED));
            app.update(|card, window, cx| card.follow(opening(), window, cx));
            assert_eq!(app.calls(), [Call::Answer(answer.clone())]);
            app.is_over("This was approved in another place");
        }
    }
}

#[gpui_kit::test]
fn progress_cannot_reverse_a_known_end_or_a_denial(cx: &mut TestAppContext) {
    for (action, result, end) in [
        ("request-approve", Outcome::Ended(APPROVED), APPROVED),
        ("request-deny", Outcome::Unknown, APPROVED),
        ("request-approve", Outcome::Unknown, DENIED),
        ("request-approve", Outcome::Unknown, NO_ACCESS),
    ] {
        let mut app = App::new(cx, open());
        app.click(action);
        app.reply(result);
        app.ends(end);
        app.update(|card, window, cx| card.follow(opening(), window, cx));
        assert_eq!(app.buttons(), ["Close"]);
    }
}

#[gpui_kit::test]
fn a_refresh_after_a_refusal_cannot_restore_that_suggestion(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.click("request-approve");
    app.reply(Outcome::NotNormal);
    app.update(|card, window, cx| card.receive(create(container()), window, cx));
    assert_eq!(app.buttons(), ["Approve once", "Deny"]);
    assert!(announced(&app.tree()).starts_with("This can’t become your normal."));
    let mut changed = container();
    changed.suggested.as_mut().unwrap().totals.containers += 1;
    app.update(|card, window, cx| card.receive(create(changed), window, cx));
    assert!(app.bounds("request-third").is_some());
}

#[gpui_kit::test]
fn identical_unreadable_refreshes_do_not_announce_a_change(cx: &mut TestAppContext) {
    let mut app = App::new(cx, unreadable());
    app.update(|card, window, cx| {
        let before = card.said.clone();
        card.receive(unreadable(), window, cx);
        assert!(card.request.exact.is_none());
        assert!(card.settled.is_none());
        assert_eq!(card.said, before);
    });
}

#[gpui_kit::test]
fn a_queued_refresh_cannot_restore_a_refused_normal(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.click("request-approve");
    app.update(|card, window, cx| card.receive(create(container()), window, cx));
    app.reply(Outcome::NotNormal);
    assert_eq!(app.buttons(), ["Approve once", "Deny"]);
    assert!(app.focused(|card| &card.deny));
    assert!(announced(&app.tree()).starts_with("This can’t become your normal."));
    assert_eq!(app.calls().len(), 1);
}

/// What became of the answer itself says more than the end.
#[gpui_kit::test]
fn the_result_of_an_answer_counts_before_the_end(cx: &mut TestAppContext) {
    fn sent(cx: &mut TestAppContext, request: Request, checks: bool) -> App<'_> {
        let mut app = App::new(cx, request);
        app.click("request-approve");
        if checks {
            app.reply(Outcome::Unknown);
            app.click("request-check");
        }
        app.ends(NO_ACCESS);
        app
    }
    for checks in [false, true] {
        let mut app = sent(cx, create(container()), checks);
        app.reply(Outcome::Done);
        assert_eq!(*app.left.borrow(), [Left::Closed]);
        let mut app = sent(cx, open(), checks);
        app.reply(Outcome::Opening(opening()));
        assert_eq!(app.question(), "Opening billing");
        let mut app = sent(cx, create(container()), checks);
        app.reply(Outcome::Ended(DENIED));
        app.is_over(ELSEWHERE);
    }
}

/// Neither an event nor a result of another request says anything about this
/// one, and a result counts only for the attempt that it belongs to.
#[gpui_kit::test]
fn what_belongs_to_something_else_is_ignored(cx: &mut TestAppContext) {
    let other = |card: &mut Card, window: &mut Window, cx: &mut Context<Card>| {
        card.end("another", NO_ACCESS, window, cx);
    };
    let mut app = App::new(cx, create(container()));
    app.update(other);
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    app.click("request-approve");
    app.update(other);
    app.reply(Outcome::NotSent);
    assert!(announced(&app.tree()).starts_with("Your answer didn’t arrive."));
    assert!(app.focused(|card| &card.deny));
    // Late, while nothing is under way, and then during the second attempt.
    let late = |card: &mut Card, window: &mut Window, cx: &mut Context<Card>| {
        card.settle(1, Outcome::Done, window, cx);
        card.settle(1, Outcome::Ended(APPROVED), window, cx);
    };
    app.update(late);
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    app.pass(1);
    app.click("request-approve");
    app.update(late);
    assert_eq!(announced(&app.tree()), words::SENDING);
    let mut another = create(container());
    another.id = "another".into();
    app.reply(Outcome::Changed(Box::new(another)));
    assert_eq!(app.question(), "Did your answer arrive?");
    assert_eq!(app.calls().len(), 2);
    assert!(app.left.borrow().is_empty());
}

#[gpui_kit::test]
fn an_end_from_elsewhere_leaves_only_close(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.ends(End::NoAccess(at(ASKED + 120)));
    let said = announced(&app.tree());
    assert!(
        said.contains("Its access ended at 10:49, and this request with it."),
        "{said}"
    );
    assert_eq!(app.buttons(), ["Close"]);
    // It stays the first end.
    app.update(|card, window, cx| {
        let end = End::Answered { approved: true };
        card.end("sample", end, window, cx);
        card.receive(create(first()), window, cx);
    });
    assert_eq!(app.question(), "web-preview wasn’t created");

    let given = |approved| {
        let over = Over::Ended(End::Answered { approved });
        words::over(&create(container()), over, None, &moment())
    };
    // Approved is not created.
    assert_eq!(given(true).question, "Let Claude Code create web-preview?");
    assert!(
        given(true)
            .reason
            .said()
            .contains("approved in another place")
    );
    assert_eq!(given(false).question, "web-preview wasn’t created");
}

/// What the app refused, with a part that it must not show.
fn unreadable() -> Request {
    Request {
        exact: Some(Exact {
            tool: "private-tool".into(),
            values: Vec::new(),
        }),
        ..wants(Wants::Unreadable)
    }
}

#[gpui_kit::test]
fn a_request_that_cannot_be_shown_has_no_answer(cx: &mut TestAppContext) {
    for place in [Place::Window, Place::MenuBar] {
        NOW.set(ASKED + 60);
        let mut app = App::at(cx, unreadable(), place, true);
        assert_eq!(app.question(), "This request can’t be shown");
        assert_eq!(app.buttons(), ["Close"]);
        assert!(app.focused(|card| &card.close));
        let tree = app.tree();
        for text in [
            "Claude Code asked at 10:47.",
            "Macus sent something that this app can’t read",
            "Nothing was approved. It ends by itself at 10:52.",
        ] {
            assert!(tree.contains(text), "{text}");
        }
        assert!(!tree.contains("private-tool"));
        app.update(|card, window, cx| {
            assert!(card.request.exact.is_none());
            card.follow(opening(), window, cx);
        });
        // Not in another way either.
        app.update(|card, window, cx| {
            card.approve(window, cx);
            card.deny(window, cx);
            card.choose_third(window, cx);
            card.show_normal(window, cx);
        });
        assert_eq!(app.question(), "This request can’t be shown");
        assert!(app.calls().is_empty() && app.left.borrow().is_empty());
        app.press("enter");
        assert_eq!(*app.left.borrow(), [Left::Closed]);
        // Reopen the request. Nobody can answer in the last minute.
        let mut app = App::at(cx, unreadable(), place, true);
        app.pass(185);
        assert!(!announced(&app.tree()).contains(words::NEAR));
        app.pass(55);
        assert_eq!(app.question(), "Nothing was approved");
        assert!(app.tree().contains("The time ran out at 10:52"));
        assert_eq!(app.buttons(), ["Close"]);
        assert!(app.calls().is_empty());
    }
}

#[gpui_kit::test]
fn the_end_of_an_unreadable_request_discloses_no_details(cx: &mut TestAppContext) {
    for place in [Place::Window, Place::MenuBar] {
        for (end, reason) in [
            (APPROVED, "This was approved in another place"),
            (DENIED, ELSEWHERE),
            (NO_ACCESS, LOST),
        ] {
            let mut app = App::at(cx, unreadable(), place, true);
            app.ends(end);
            assert!(!app.tree().contains("private-tool"));
            assert_eq!(
                app.question(),
                if end == APPROVED {
                    "This request can’t be shown"
                } else {
                    "Nothing was approved"
                }
            );
            assert!(app.calls().is_empty());
            app.is_over(reason);
        }
    }
}

#[gpui_kit::test]
fn a_change_can_make_a_request_unreadable_and_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.reply(Outcome::Changed(Box::new(unreadable())));
    assert_eq!(app.question(), "This request can’t be shown");
    assert_eq!(app.buttons(), ["Close"]);
    assert!(app.focused(|card| &card.close));
    let said = announced(&app.tree());
    assert!(said.contains("this app can’t read"), "{said}");

    app.update(|card, window, cx| card.receive(create(container()), window, cx));
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    assert!(app.focused(|card| &card.deny));
    // Nobody can have read it so quickly.
    app.click("request-approve");
    assert_eq!(app.calls().len(), 1);
}

#[gpui_kit::test]
fn a_change_shows_again_and_a_quick_yes_does_not_count(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.click("request-approve");
    assert_eq!(
        app.calls(),
        [Call::Answer(Answer::ApproveAsNormal(normal(2)))]
    );
    let mut lower = normal(1);
    lower.totals.containers = 2;
    let changed = create(because(vec![Why::Above(lower)]));
    app.reply(Outcome::Changed(Box::new(changed.clone())));
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    assert!(app.focused(|card| &card.deny));
    let said = announced(&app.tree());
    assert!(said.starts_with("Your normal changed meanwhile."), "{said}");
    let boxes = labels(&app.tree(), "Group");
    let shown = "Nothing was approved. This goes beyond it now: Memory: 2 GiB.";
    assert!(boxes.iter().any(|text| text.contains(shown)), "{boxes:?}");

    app.click("request-approve");
    assert_eq!(app.calls().len(), 1);
    app.pass(1);
    app.click("request-approve");
    assert_eq!(app.calls().len(), 2);
}

#[gpui_kit::test]
fn a_held_answer_cannot_follow_a_new_request_version(cx: &mut TestAppContext) {
    for (button, answer) in [
        ("request-approve", Answer::Approve),
        ("request-deny", Answer::Deny),
    ] {
        let mut app = App::new(cx, create(container()));
        app.resize(800., 540.);
        let here = app.bounds(button).unwrap().center();
        let left = gpui_kit::MouseButton::Left;
        app.w.simulate_mouse_down(here, left, Modifiers::default());
        let mut changed = container();
        changed.purpose = "A different purpose".into();
        app.update(|card, window, cx| card.receive(create(changed), window, cx));
        app.pass(2);
        assert!(app.bounds(button).unwrap().contains(&here));
        app.w.simulate_mouse_up(here, left, Modifiers::default());
        assert!(app.calls().is_empty());
        app.click(button);
        assert_eq!(app.calls(), [Call::Answer(answer)]);
    }
}

#[gpui_kit::test]
fn a_held_approval_cannot_cross_steps(cx: &mut TestAppContext) {
    for back in [false, true] {
        let mut app = App::new(cx, create(container()));
        app.resize(800., 540.);
        let once = app.bounds("request-approve").unwrap();
        app.click("request-third");
        let second = app.bounds("request-approve").unwrap();
        let here = once.intersect(&second).center();
        assert!(once.contains(&here) && second.contains(&here));
        if !back {
            app.click("request-back");
        }
        let left = gpui_kit::MouseButton::Left;
        app.w.simulate_mouse_down(here, left, Modifiers::default());
        app.update(|card, window, cx| {
            if back {
                card.go_back(window, cx);
            } else {
                card.show_normal(window, cx);
            }
        });
        app.pass(2);
        assert!(app.bounds("request-approve").unwrap().contains(&here));
        app.w.simulate_mouse_up(here, left, Modifiers::default());
        assert!(app.calls().is_empty());
        app.click("request-approve");
        let answer = if back {
            Answer::Approve
        } else {
            Answer::ApproveAsNormal(normal(2))
        };
        assert_eq!(app.calls(), [Call::Answer(answer)]);
    }
}

#[gpui_kit::test]
fn a_no_counts_at_once(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.update(|card, window, cx| {
        let mut other = create(container());
        other.id = "another".into();
        card.receive(other, window, cx);
    });
    // Another request never takes the place of this one.
    assert_eq!(announced(&app.tree()), "");
    let mut grown = container();
    grown.now = totals(3, 6, 4, 30);
    app.update(|card, window, cx| card.receive(create(grown), window, cx));
    assert!(announced(&app.tree()).starts_with("This changed meanwhile."));
    app.click("request-deny");
    assert_eq!(app.calls(), [Call::Answer(Answer::Deny)]);
}

#[gpui_kit::test]
fn a_change_waits_for_the_answer_that_is_under_way(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.update(|card, window, cx| card.receive(create(first()), window, cx));
    assert_eq!(announced(&app.tree()), words::SENDING);
    app.reply(Outcome::NotSent);
    assert!(announced(&app.tree()).starts_with("This changed meanwhile."));
    assert!(app.focused(|card| &card.deny));
}

/// The result is newer than what came while the answer was under way.
#[gpui_kit::test]
fn an_older_change_does_not_come_back(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.update(|card, window, cx| card.receive(create(first()), window, cx));
    let mut now = container();
    now.purpose = "To show the newest one".into();
    app.reply(Outcome::Changed(Box::new(create(now.clone()))));
    app.w.executor().advance_clock(SETTLE);
    app.click("request-approve");
    app.reply(Outcome::NotSent);
    assert!(announced(&app.tree()).starts_with("Your answer didn’t arrive."));
    let shown = app.card.read_with(app.w, |card, _| card.request.clone());
    assert!(shown == create(now));
}

#[gpui_kit::test]
fn a_change_is_not_lost_while_the_result_is_unknown(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.reply(Outcome::Unknown);
    app.update(|card, window, cx| card.receive(create(first()), window, cx));
    assert_eq!(app.question(), "Did your answer arrive?");
    app.click("request-check");
    app.reply(Outcome::NotSent);
    assert!(announced(&app.tree()).starts_with("This changed meanwhile."));
}

#[gpui_kit::test]
fn an_identical_queued_version_keeps_an_immediate_retry(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-approve");
    app.update(|card, window, cx| card.receive(create(container()), window, cx));
    app.reply(Outcome::NotConfirmed);
    app.click("request-approve");
    assert_eq!(
        app.calls(),
        [Call::Answer(Answer::Approve), Call::Answer(Answer::Approve)]
    );
}

#[gpui_kit::test]
fn without_touch_id_nothing_is_sent_and_nothing_is_lost(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.set_field(1, "12");
    app.click("request-approve");
    app.reply(Outcome::NotConfirmed);
    assert_eq!(app.question(), "Make this the new normal?");
    app.click("request-approve");
    let mut chosen = normal(2);
    chosen.totals.cpus = 12;
    let answer = Call::Answer(Answer::ApproveAsNormal(chosen));
    assert_eq!(app.calls(), [answer.clone(), answer]);
}

#[gpui_kit::test]
fn a_wrong_total_cannot_be_sent(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    assert!(app.focused(|card| &card.back));
    app.set_field(2, "4");
    let said = announced(&app.tree());
    assert!(said.starts_with("Memory: at least 5 GiB."), "{said}");
    let fields = labels(&app.tree(), "TextInput");
    assert!(fields[2].contains("at least 5 GiB"), "{fields:?}");
    app.click("request-approve");
    assert!(app.calls().is_empty());

    // The numbers stay after **Back**.
    app.click("request-back");
    assert!(app.focused(|card| &card.deny));
    app.click("request-third");
    app.click("request-approve");
    assert!(app.calls().is_empty());
    app.set_field(2, "5");
    app.click("request-approve");
    let mut chosen = normal(2);
    chosen.totals.memory = 5 * GIB;
    assert_eq!(app.calls(), [Call::Answer(Answer::ApproveAsNormal(chosen))]);

    app.reply(Outcome::NotNormal);
    // Even though we sent edited totals, a refresh of the source suggestion stays hidden.
    app.update(|card, window, cx| card.receive(create(container()), window, cx));
    assert!(announced(&app.tree()).starts_with("This can’t become your normal."));
    assert!(app.bounds("request-third").is_none());
    assert_eq!(app.buttons(), ["Approve once", "Deny"]);
}

#[gpui_kit::test]
fn each_total_is_checked_at_its_field(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    // What the project has with this container, and what it is offered.
    let fields = [
        ("Containers", 3, "3"),
        ("CPUs", 6, "6"),
        ("Memory", 5, "6"),
        ("Disk", 30, "30"),
    ];
    for (index, (name, least, offered)) in fields.into_iter().enumerate() {
        let small = (least - 1).to_string();
        for (text, problem) in [
            ("", "enter a number."),
            (&small[..], "at least "),
            ("10000", "at most 9999"),
            ("two", "use a whole number."),
        ] {
            app.set_field(index, text);
            let tree = app.tree();
            let problem = format!("{name}: {problem}");
            assert!(announced(&tree).starts_with(&problem), "{problem}");
            let said = labels(&tree, "TextInput");
            for (at, field) in said.iter().enumerate() {
                assert_eq!(field.contains(&problem), at == index, "{field}");
            }
            // The button is off, by pointer and by keyboard.
            app.click("request-approve");
            app.press("enter");
            assert!(app.calls().is_empty(), "{problem}");
        }
        app.set_field(index, offered);
    }
    app.click("request-approve");
    assert_eq!(
        app.calls(),
        [Call::Answer(Answer::ApproveAsNormal(normal(2)))]
    );
}

#[gpui_kit::test]
fn a_first_normal_goes_out_with_the_last_button_only(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(first()));
    app.click("request-third");
    assert_eq!(app.question(), "Make this the normal?");
    let main = "Approve and make this the normal";
    assert_eq!(app.buttons(), [main, "Back"]);
    app.set_field(0, "7");
    app.click("request-back");
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    app.click("request-third");
    let fields = labels(&app.tree(), "TextInput");
    assert_eq!(fields[0], "Containers together");
    assert!(app.calls().is_empty());
    app.click("request-approve");
    let mut chosen = first().suggested.unwrap();
    chosen.totals.containers = 7;
    assert_eq!(app.calls(), [Call::Answer(Answer::ApproveAsNormal(chosen))]);
}

/// The issue: the card showed B, and its answer would have had A.
#[gpui_kit::test]
fn a_mismatched_suggestion_leaves_once_and_no(cx: &mut TestAppContext) {
    let wrong = || {
        create(Container {
            suggested: Some(Normal {
                images: vec![image(18)],
                ..normal(2)
            }),
            ..first()
        })
    };
    let mut panel = App::at(cx, wrong(), Place::MenuBar, true);
    assert!(panel.bounds("request-third").is_none());
    panel.update(|card, window, cx| card.choose_third(window, cx));
    assert!(panel.calls().is_empty() && panel.left.borrow().is_empty());

    let mut app = App::new(cx, wrong());
    assert_eq!(app.buttons(), ["Approve once", "Deny"]);
    app.update(|card, window, cx| card.show_normal(window, cx));
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    app.click("request-approve");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);

    // It can also come while the second step is open.
    let mut app = App::new(cx, create(first()));
    app.click("request-third");
    app.update(|card, window, cx| card.receive(wrong(), window, cx));
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    assert_eq!(app.buttons(), ["Approve once", "Deny"]);
    app.click("request-deny");
    assert_eq!(app.calls(), [Call::Answer(Answer::Deny)]);
}

/// Every limit, image and total that the second step says is in the answer, and
/// nothing else is.
#[gpui_kit::test]
fn the_answer_is_what_the_second_step_shows(cx: &mut TestAppContext) {
    let (a, b) = (
        twin(2, "sha256:3f1c9a07b2c4d5e6"),
        twin(2, "sha256:8d20c51be9a1f0b7"),
    );
    let mut asked = extends(vec![a.clone(), image(18)], b.clone());
    asked.size.memory = Some(2_000_000_000);
    asked.suggested.as_mut().unwrap().each.memory = 2_000_000_000;
    let mut app = App::new(cx, create(asked));
    app.click("request-third");
    for (index, text) in ["4", "9", "7", "50"].into_iter().enumerate() {
        app.set_field(index, text);
    }
    let tree = app.tree();
    let shown = labels(&tree, "Group");
    for limit in [
        "CPUs: Up to 2",
        "Memory: Up to 2,000,000,000 bytes. Was 1 GiB",
        "Disk: Up to 10 GiB, and no access to your files",
        "Images: Debian 12 from 18 December, 3f1c9a07b2c4. Debian 12 from 2 December. \
         Debian 12 from 18 December, 8d20c51be9a1. New. A newer one asks again.",
    ] {
        assert!(shown.iter().any(|text| text == limit), "{limit}: {shown:?}");
    }
    app.click("request-approve");
    let answer = Normal {
        each: Limits {
            memory: 2_000_000_000,
            ..limits(2, 0, 10)
        },
        images: vec![a, image(18), b],
        totals: totals(4, 9, 7, 50),
    };
    assert_eq!(app.calls(), [Call::Answer(Answer::ApproveAsNormal(answer))]);
}

#[gpui_kit::test]
fn a_late_field_event_cannot_replace_the_result(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    let input = app
        .w
        .update(|_, cx| app.card.read(cx).form.as_ref().unwrap().fields[0].clone());
    let late_event = |app: &mut App<'_>| {
        let said = announced(&app.tree());
        app.w.update(|_, cx| {
            input.update(cx, |_, cx| cx.emit(InputEvent::Change));
        });
        assert_eq!(announced(&app.tree()), said);
    };
    app.click("request-back");
    late_event(&mut app);
    app.click("request-third");
    app.click("request-approve");
    assert_eq!(announced(&app.tree()), words::SENDING);
    late_event(&mut app);
    app.reply(Outcome::Unknown);
    assert_eq!(app.buttons(), ["Check again", "Close"]);
    late_event(&mut app);
    app.click("request-check");
    app.ends(DENIED);
    late_event(&mut app);
    app.reply(Outcome::NotSent);
    late_event(&mut app);
    app.update(|card, _, _| assert!(card.form.is_none()));
    app.is_over(ELSEWHERE);
}

#[gpui_kit::test]
fn the_end_takes_the_second_step_away(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.set_field(1, "9");
    app.pass(240);
    assert_eq!(app.question(), "web-preview wasn’t created");
    assert!(labels(&app.tree(), "TextInput").is_empty());
    assert!(app.focused(|card| &card.close));
    app.update(|card, window, cx| card.show_normal(window, cx));
    assert_eq!(app.buttons(), ["Close"]);
    assert!(app.calls().is_empty());
}

#[gpui_kit::test]
fn a_project_opens_step_by_step(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(opening()));
    assert_eq!(app.question(), "Opening billing");
    assert_eq!(app.buttons(), ["Cancel"]);
    let failed = Opening {
        stopped: Some(at(ASKED + 43)),
        ..opening()
    };
    let different = Opening {
        approved: failed.approved + Duration::from_nanos(1),
        ..failed.clone()
    };
    app.update(|card, window, cx| card.follow(different, window, cx));
    assert_eq!(app.buttons(), ["Cancel"]);
    app.update(|card, window, cx| card.follow(failed.clone(), window, cx));
    assert_eq!(app.question(), "billing isn’t open yet");
    let said = announced(&app.tree());
    assert!(said.contains("Your approval is kept."), "{said}");
    app.pass(1);
    app.press("tab");
    app.press("enter");
    assert_eq!(app.calls()[1..], [Call::Again]);
    // The button is gone, and the focus is not lost.
    assert_eq!(app.question(), "Opening billing");
    assert!(app.focused(|card| &card.cancel));

    let ready = Opening {
        access: Some(at(ASKED + 50)),
        ..opening()
    };
    app.update(|card, window, cx| card.follow(ready, window, cx));
    assert_eq!(app.question(), "billing is open");
    assert!(app.focused(|card| &card.close));
    // A late failed step cannot offer to retry a project that is open.
    app.update(|card, window, cx| card.follow(failed, window, cx));
    assert_eq!(app.question(), "billing is open");
    assert_eq!(app.buttons(), ["Close"]);
    // Nothing is left to cancel.
    app.click("request-close");
    assert_eq!(app.calls().len(), 2);
}

#[gpui_kit::test]
fn a_retried_step_ignores_repeated_stops_but_can_fail_again(cx: &mut TestAppContext) {
    let stopped = |made, when: u64| Opening {
        made,
        stopped: Some(at(ASKED + when)),
        ..opening()
    };
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(stopped(None, 40)));
    for when in [40, 44] {
        assert_eq!(app.buttons(), ["Cancel", "Try again"]);
        app.pass(1);
        app.click("request-again");
        let said = announced(&app.tree());
        for old in [when, when - 1] {
            app.update(|card, window, cx| card.follow(stopped(None, old), window, cx));
            assert_eq!(app.buttons(), ["Cancel"]);
            assert_eq!(announced(&app.tree()), said);
        }
        app.update(|card, window, cx| {
            card.follow(
                Opening {
                    made: None,
                    ..opening()
                },
                window,
                cx,
            );
            card.go_on((Step::Making, at(ASKED + when)), window, cx);
        });
        assert_eq!(app.buttons(), ["Cancel"]);
        if when == 40 {
            app.update(|card, window, cx| card.follow(stopped(None, 44), window, cx));
        }
    }
    // A later step may fail within the same clock tick.
    app.update(|card, window, cx| card.follow(stopped(Some(at(ASKED + 44)), 44), window, cx));
    assert_eq!(app.buttons(), ["Cancel", "Try again"]);
    assert_eq!(
        app.calls(),
        [Call::Answer(Answer::Approve), Call::Again, Call::Again]
    );
}

#[gpui_kit::test]
fn saved_approval_outlives_the_request_but_never_revives_a_finished_card(cx: &mut TestAppContext) {
    for approved in [at(ASKED), at(ASKED + DAY - 1)] {
        let saved = Opening {
            approved,
            made: None,
            ..opening()
        };
        let mut app = App::start(cx, open(), Place::Window, true, Some(saved));
        assert!(clock() > open().ends);
        assert_eq!(app.question(), "Opening billing");
        assert_eq!(app.buttons(), ["Cancel"]);
        assert!(app.focused(|card| &card.cancel));
        assert!(announced(&app.tree()).contains("Opening billing"));
        app.update(|card, window, cx| {
            assert!(card.time.is_none());
            card.approve(window, cx);
            card.deny(window, cx);
        });
        app.press("escape");
        assert!(app.calls().is_empty());
    }
    let mut app = App::new(cx, open());
    app.ends(DENIED);
    app.update(|card, window, cx| {
        card.follow(opening(), window, cx);
        for invalid in [
            Opening {
                approved: at(ASKED - 1),
                ..opening()
            },
            Opening {
                approved: at(ASKED + DAY),
                ..opening()
            },
            Opening {
                approved: at(ASKED + DAY + 1),
                ..opening()
            },
            Opening {
                request_id: "wrong".into(),
                ..opening()
            },
            Opening {
                agent: "Codex".into(),
                ..opening()
            },
            Opening {
                project: "shop".into(),
                ..opening()
            },
        ] {
            assert!(
                Card::resume(
                    open(),
                    invalid,
                    card.host.clone(),
                    Place::Window,
                    window,
                    cx
                )
                .is_none()
            );
        }
    });
    app.is_over(ELSEWHERE);
}

#[gpui_kit::test]
fn a_delayed_close_never_cancels_a_project(cx: &mut TestAppContext) {
    for approved in [false, true] {
        let mut app = App::new(cx, open());
        app.click("request-approve");
        app.reply(Outcome::Unknown);
        if approved {
            app.ends(APPROVED);
        }
        assert!(app.focused(|card| &card.close));
        let dismiss = Card::close;
        app.update(|card, window, cx| card.follow(opening(), window, cx));
        app.pass(2);
        app.update(dismiss);
        assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
        assert_eq!(*app.left.borrow(), [Left::Closed]);
    }
}

#[gpui_kit::test]
fn a_press_across_new_progress_cannot_cancel_or_retry(cx: &mut TestAppContext) {
    for approved in [false, true] {
        for stopped in [None, Some(at(ASKED + 42))] {
            let mut app = App::new(cx, open());
            app.click("request-approve");
            app.reply(Outcome::Unknown);
            if approved {
                app.ends(APPROVED);
            }
            let close = app.bounds("request-close").unwrap().center();
            let left = gpui_kit::MouseButton::Left;
            app.w.simulate_mouse_down(close, left, Modifiers::default());
            app.update(|card, window, cx| {
                card.follow(
                    Opening {
                        stopped,
                        ..opening()
                    },
                    window,
                    cx,
                )
            });
            app.w.simulate_mouse_up(close, left, Modifiers::default());
            assert!(app.focused(|card| &card.cancel));
            assert!(app.bounds("request-close").is_none());
            app.press("enter");
            app.click("request-cancel");
            if stopped.is_some() {
                app.click("request-again");
            }
            assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
            assert!(app.left.borrow().is_empty());
            app.pass(1);
            app.click("request-cancel");
            assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Cancel]);
            assert_eq!(*app.left.borrow(), [Left::Closed]);
        }
    }
}

#[gpui_kit::test]
fn a_held_retry_cannot_act_on_another_failure(cx: &mut TestAppContext) {
    let first = Opening {
        made: None,
        stopped: Some(at(ASKED + 42)),
        ..opening()
    };
    // The same step can stop again, or a later step can stop at the same time.
    for newer in [
        Opening {
            stopped: Some(at(ASKED + 43)),
            ..first.clone()
        },
        Opening {
            made: Some(at(ASKED + 42)),
            ..first.clone()
        },
    ] {
        for held in [2, 0] {
            let mut app = App::new(cx, open());
            app.click("request-approve");
            app.reply(Outcome::Opening(first.clone()));
            app.pass(1);
            let here = app.bounds("request-again").unwrap().center();
            let left = gpui_kit::MouseButton::Left;
            app.w.simulate_mouse_down(here, left, Modifiers::default());
            app.update(|card, window, cx| card.follow(newer.clone(), window, cx));
            app.pass(held);
            assert!(app.bounds("request-again").unwrap().contains(&here));
            app.w.simulate_mouse_up(here, left, Modifiers::default());
            assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
            app.click("request-again");
            assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);
        }
    }
}

#[gpui_kit::test]
fn a_held_check_cannot_retry_a_failed_step(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Unknown);
    app.press("tab");
    assert!(app.focused(|card| &card.main));
    let at_check = app.bounds("request-check").unwrap().center();
    let left = gpui_kit::MouseButton::Left;
    app.w
        .simulate_mouse_down(at_check, left, Modifiers::default());
    let stopped = |when| Opening {
        stopped: Some(at(when)),
        ..opening()
    };
    app.update(|card, window, cx| card.follow(stopped(ASKED + 42), window, cx));
    app.pass(2);
    app.w
        .simulate_mouse_up(at_check, left, Modifiers::default());
    app.update(|card, window, cx| {
        card.check(window, cx);
        card.follow(stopped(ASKED + 43), window, cx);
        card.go_on((Step::Access, at(ASKED + 42)), window, cx);
    });
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    assert_eq!(app.buttons(), ["Cancel", "Try again"]);
    app.press("tab");
    assert!(app.focused(|card| &card.again));
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);
}

#[gpui_kit::test]
fn a_double_return_on_approval_does_not_cancel_the_project(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.press("tab");
    app.press("enter");
    app.reply(Outcome::Opening(opening()));
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    assert!(app.focused(|card| &card.cancel));
    app.pass(1);
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Cancel]);
}

#[gpui_kit::test]
fn a_double_return_on_retry_does_not_cancel_the_project(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(Opening {
        stopped: Some(at(ASKED + 42)),
        ..opening()
    }));
    app.pass(1);
    app.press("tab");
    app.press("enter");
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);
    assert!(app.focused(|card| &card.cancel));
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);
}

#[gpui_kit::test]
fn a_second_return_cannot_deny_what_the_owner_tried_to_approve(cx: &mut TestAppContext) {
    for outcome in [
        Outcome::NotConfirmed,
        Outcome::NotSent,
        Outcome::Changed(Box::new(create(first()))),
    ] {
        let mut app = App::new(cx, create(container()));
        app.press("tab");
        app.press("enter");
        app.reply(outcome);
        assert!(app.focused(|card| &card.deny));
        app.press("enter");
        assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
        app.pass(1);
        app.press("enter");
        assert_eq!(
            app.calls(),
            [Call::Answer(Answer::Approve), Call::Answer(Answer::Deny)]
        );
    }
    let mut app = App::new(cx, create(container()));
    app.click("request-third");
    app.press("enter");
    app.press("enter");
    assert!(app.calls().is_empty());
    app.click("request-deny");
    assert_eq!(app.calls(), [Call::Answer(Answer::Deny)]);
}

#[gpui_kit::test]
fn a_host_can_reject_mismatched_saved_progress_before_creating_a_card(cx: &mut TestAppContext) {
    let app = App::new(cx, create(container()));
    let current = app.card.clone();
    app.w.update(|window, cx| {
        let host = current.read(cx).host.clone();
        let mut other = open();
        other.id = "other".into();
        for request in [other, create(container())] {
            let resumed: Option<Entity<Card>> =
                Card::resume(request, opening(), host.clone(), Place::Window, window, cx);
            assert!(resumed.is_none());
            assert!(current.read(cx).deny.is_focused(window));
        }
    });
    assert!(app.calls().is_empty());
    assert!(app.left.borrow().is_empty());
}

#[gpui_kit::test]
fn a_retry_survives_closing_and_reopening(cx: &mut TestAppContext) {
    let stopped = |when| Opening {
        stopped: Some(at(ASKED + when)),
        ..opening()
    };
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(stopped(42)));
    let saved = Rc::new(RefCell::new(SavedOpening::from(stopped(42))));
    let host = saved.clone();
    app.update(|card, _, _| {
        let send = card.host.again.clone();
        card.host.again = Rc::new(move |request| {
            let mut state = host.borrow_mut();
            assert!(state.retry(request) == Some(&stopped(42)));
            send(request);
        });
    });
    app.pass(1);
    app.click("request-again");
    assert_eq!(app.buttons(), ["Cancel"]);
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);

    let mut saved = saved.borrow_mut();
    assert!(saved.retry(&open()).is_none());
    let stale = [
        stopped(42),
        stopped(41),
        Opening {
            request_id: "other".into(),
            ..stopped(43)
        },
        Opening {
            approved: opening().approved + Duration::from_millis(1),
            ..stopped(43)
        },
    ];
    for report in &stale {
        assert!(!saved.follow(report.clone()));
    }
    let mut resumed = App::start(cx, open(), Place::Window, true, Some(saved.clone()));
    assert_eq!(resumed.buttons(), ["Cancel"]);
    for report in stale {
        resumed.update(|card, window, cx| card.follow(report, window, cx));
        assert_eq!(resumed.buttons(), ["Cancel"]);
    }
    assert!(saved.follow(stopped(43)));
    resumed.update(|card, window, cx| card.follow(stopped(43), window, cx));
    assert_eq!(resumed.buttons(), ["Cancel", "Try again"]);
    assert!(resumed.calls().is_empty());
    resumed.press("escape");
    let mut failed = App::start(cx, open(), Place::Window, true, Some(saved.clone()));
    assert_eq!(failed.buttons(), ["Cancel", "Try again"]);
}

#[gpui_kit::test]
fn a_saved_retry_needs_the_same_request_and_approval(cx: &mut TestAppContext) {
    let mut other = open();
    other.id = "other".into();
    let mut saved = SavedOpening::from(Opening {
        made: None,
        stopped: Some(at(ASKED + 42)),
        ..opening()
    });
    assert!(saved.retry(&other).is_none());
    assert!(saved.retry(&open()).is_some());
    let app = App::new(cx, open());
    let current = app.card.clone();
    app.w.update(|window, cx| {
        let host = current.read(cx).host.clone();
        assert!(Card::resume(other, saved.clone(), host, Place::Window, window, cx).is_none());
        assert!(current.read(cx).deny.is_focused(window));
    });
    assert!(!saved.follow(Opening {
        approved: at(ASKED + 32),
        ..opening()
    }));
    assert!(saved.follow(Opening {
        made: Some(at(ASKED + 42)),
        stopped: Some(at(ASKED + 42)),
        ..opening()
    }));
    let mut next = App::start(cx, open(), Place::Window, true, Some(saved));
    assert_eq!(next.buttons(), ["Cancel", "Try again"]);
}

#[gpui_kit::test]
fn reopening_requires_a_fresh_press_to_cancel_or_retry(cx: &mut TestAppContext) {
    for stopped in [None, Some(at(ASKED + 44))] {
        let mut app = App::start(
            cx,
            open(),
            Place::Window,
            true,
            Some(Opening {
                stopped,
                ..opening()
            }),
        );
        app.press("enter");
        assert!(app.calls().is_empty());
        if stopped.is_some() {
            app.click("request-again");
            assert!(app.calls().is_empty());
        }
        app.pass(1);
        if stopped.is_some() {
            app.click("request-again");
            assert_eq!(app.calls(), [Call::Again]);
            app.press("escape");
        } else {
            app.press("enter");
            assert_eq!(app.calls(), [Call::Cancel]);
        }
        assert_eq!(*app.left.borrow(), [Left::Closed]);
    }
}

#[gpui_kit::test]
fn a_click_where_cancel_was_cannot_retry_the_project(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(opening()));
    app.pass(2);
    let cancel = app.bounds("request-cancel").unwrap();
    app.update(|card, window, cx| {
        card.follow(
            Opening {
                stopped: Some(at(ASKED + 42)),
                ..opening()
            },
            window,
            cx,
        )
    });
    let retry = app.bounds("request-again").unwrap();
    let target = cancel.intersect(&retry).center();
    assert!(
        cancel.contains(&target) && retry.contains(&target),
        "{cancel:?}, {retry:?}"
    );
    app.w.simulate_click(target, Modifiers::default());
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    app.pass(1);
    app.click("request-again");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Again]);
}

#[gpui_kit::test]
fn a_click_where_retry_was_cannot_cancel_the_project(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(Opening {
        made: None,
        stopped: Some(at(ASKED + 32)),
        ..opening()
    }));
    app.pass(2);
    let retry = app.bounds("request-again").unwrap();
    assert!(app.focused(|card| &card.cancel));
    app.update(|card, window, cx| card.follow(opening(), window, cx));
    let cancel = app.bounds("request-cancel").unwrap();
    let target = cancel.intersect(&retry).center();
    assert!(
        retry.contains(&target) && cancel.contains(&target),
        "{retry:?}, {cancel:?}"
    );
    app.w.simulate_click(target, Modifiers::default());
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    app.pass(1);
    app.click("request-cancel");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Cancel]);
}

#[gpui_kit::test]
fn return_on_a_disappearing_retry_does_not_cancel_the_next_step(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(Opening {
        made: None,
        stopped: Some(at(ASKED + 32)),
        ..opening()
    }));
    app.press("tab");
    assert!(app.focused(|card| &card.again));
    app.update(|card, window, cx| card.follow(opening(), window, cx));
    assert!(app.focused(|card| &card.cancel));
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    app.pass(1);
    app.press("enter");
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve), Call::Cancel]);
}

#[gpui_kit::test]
fn cancel_stops_and_escape_does_not(cx: &mut TestAppContext) {
    let mut app = App::new(cx, open());
    app.click("request-approve");
    app.reply(Outcome::Opening(opening()));
    app.press("escape");
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);

    // Reopening gets the progress without another approval.
    let mut app = App::new(cx, open());
    app.update(|card, window, cx| card.follow(opening(), window, cx));
    assert_eq!(app.question(), "Opening billing");
    app.pass(1);
    app.click("request-cancel");
    assert_eq!(app.calls(), [Call::Cancel]);
}

#[gpui_kit::test]
fn the_menu_bar_leads_to_the_window(cx: &mut TestAppContext) {
    let mut app = App::at(cx, create(container()), Place::MenuBar, false);
    app.click("request-third");
    assert_eq!(*app.left.borrow(), [Left::ForWindow]);
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    app.update(|card, window, cx| card.show_normal(window, cx));
    assert_eq!(app.question(), "Let Claude Code create web-preview?");
    let third = labels(&app.tree(), "Button");
    let opens = "Opens Macus to show you all of it.";
    assert!(third.iter().any(|text| text.contains(opens)), "{third:?}");
    assert!(app.calls().is_empty());
}

/// As in the approved pictures. A screen reader gets the usual spaces.
#[gpui_kit::test]
fn a_question_in_the_menu_bar_has_two_even_lines(cx: &mut TestAppContext) {
    let join = wants(Wants::JoinProject {
        project: "shop".into(),
        repository: "acme/shop".into(),
        owner: "Claude Code".into(),
        containers: vec!["web-build".into()],
    });
    let join = Request {
        agent: "Codex".into(),
        ..join
    };
    let drawn = |request: &Request| {
        let question = words::with_names(&words::question(request), request);
        view::even(question, 28., |text| text.chars().count() as f32)
    };
    let questions = [
        (open(), "Open a project\nfor Claude\u{a0}Code?"),
        (join, "Let Codex into\nClaude\u{a0}Code’s project?"),
        (
            create(container()),
            "Let Claude\u{a0}Code\ncreate web-preview?",
        ),
    ];
    for (request, lines) in questions {
        assert_eq!(drawn(&request), lines);
        let question = words::question(&request);
        let mut app = App::at(cx, request, Place::MenuBar, true);
        assert_eq!(app.question(), question);
        let height = app.bounds("request-question").unwrap().size.height;
        assert_eq!(height, px(50.));
        let about = labels(&app.tree(), "Paragraph")[0].clone();
        assert!(about.ends_with("Asked at 10:47."), "{about}");
        assert!(words::with_time(about).ends_with("Asked at\u{a0}10:47."));
    }
    // One line, and one that has no room in two.
    let width = |text: &str| text.len() as f32;
    assert_eq!(view::even("one line".into(), 8., width), "one line");
    let long = "Let it create a-name-that-is-too-long?";
    assert_eq!(view::even(long.into(), 20., width), long);
}

/// The card for the menu bar is 420 wide. A text that has no room there goes on
/// in the next line. Only a long name in the title ends with an ellipsis, and
/// the exact request has all of it.
#[gpui_kit::test]
fn in_the_menu_bar_nothing_is_cut(cx: &mut TestAppContext) {
    let name = "a".repeat(63);
    let release = |end: &str| Image {
        release: format!("Debian 12 with a long name that ends in {end}"),
        digest: end.into(),
        ..image(2)
    };
    let long = create(Container {
        project: name.clone(),
        name: name.clone(),
        image: release("two"),
        why: vec![Why::Above(Normal {
            images: vec![release("one")],
            ..normal(1)
        })],
        ..container()
    });
    let join = wants(Wants::JoinProject {
        project: name.clone(),
        repository: format!("{name}/{name}"),
        owner: "Claude Code".into(),
        containers: vec![name.clone(); 3],
    });
    let again = wants(Wants::ReopenProject {
        claim: claim(&name),
        closed: at(ASKED - 8 * DAY),
        containers: 2,
    });
    let full = wants(Wants::NoMoreProjects {
        claim: claim(&name),
        most: 64,
    });
    for (index, mut request) in [long, join, again, full].into_iter().enumerate() {
        // The longest line beside the buttons.
        request.ends = at(ASKED + 3 * DAY);
        let mut app = App::at(cx, request, Place::MenuBar, true);
        app.resize(1000., 1400.);
        let card = app.bounds("request-card").unwrap();
        assert_eq!(card.size.width, px(420.));
        // Nothing is wider or higher than its room.
        let more = app
            .card
            .read_with(app.w, |card, _| card.scroll.max_offset());
        assert_eq!((more.x, more.y), (px(0.), px(0.)), "{index}");
        let [note, deny, main] = ["request-note", "request-deny", "request-approve"]
            .map(|part| app.bounds(part).unwrap());
        assert!(card.left() < note.left() && note.right() <= deny.left());
        assert!(deny.right() <= main.left() && main.right() < card.right());
        assert!(note.size.width >= px(100.), "{note:?}");
        let about = app.bounds("request-about").unwrap();
        assert!(about.right() < card.right());
        if index > 0 {
            continue;
        }
        // Two images whose names differ only at their end.
        let reason = app.bounds("request-reason").unwrap();
        let line = app.bounds("request-row-0").unwrap();
        let image = app.bounds("request-row-1").unwrap();
        assert!(line.size.height <= px(40.), "{line:?}");
        assert!(image.size.height >= px(80.), "{image:?}");
        assert!(image.is_contained_within(&reason));
    }
}

#[gpui_kit::test]
fn without_room_there_is_no_yes(cx: &mut TestAppContext) {
    let full = wants(Wants::NoMoreProjects {
        claim: claim("billing"),
        most: 64,
    });
    let mut app = App::new(cx, full);
    app.click("request-approve");
    assert!(app.calls().is_empty());
    assert_eq!(*app.left.borrow(), [Left::ForProjects]);
}

#[gpui_kit::test]
fn a_second_click_on_open_cannot_jump_to_projects(cx: &mut TestAppContext) {
    // Keep both versions scrolling so the two main buttons overlap.
    let mut request = open();
    request.exact.as_mut().unwrap().values = (0..12)
        .map(|i| (format!("field-{i}"), Some("an example value".into())))
        .collect();
    let mut app = App::new(cx, request.clone());
    app.resize(800., 540.);
    let here = app.bounds("request-approve").unwrap().center();
    app.w.simulate_click(here, Modifiers::default());
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
    app.reply(Outcome::Changed(Box::new(Request {
        wants: Wants::NoMoreProjects {
            claim: claim("billing"),
            most: 64,
        },
        ..request
    })));
    assert_eq!(app.buttons(), ["Deny", "Show projects"]);
    assert!(app.bounds("request-approve").unwrap().contains(&here));
    app.w.simulate_click(here, Modifiers::default());
    assert!(app.left.borrow().is_empty());
    app.pass(1);
    app.click("request-approve");
    assert_eq!(*app.left.borrow(), [Left::ForProjects]);
    assert_eq!(app.calls(), [Call::Answer(Answer::Approve)]);
}

#[gpui_kit::test]
fn show_projects_checks_the_deadline_even_without_a_timer(cx: &mut TestAppContext) {
    let full = wants(Wants::NoMoreProjects {
        claim: claim("billing"),
        most: 64,
    });
    let mut app = App::new(cx, full);
    NOW.set(ASKED + 300);
    app.click("request-approve");
    assert!(app.calls().is_empty() && app.left.borrow().is_empty());
    app.is_over("The time ran out at 10:52");
}

#[gpui_kit::test]
fn the_keyboard_reaches_everything_and_stays_inside(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.press("tab");
    assert!(app.focused(|card| &card.main));
    app.press("tab");
    assert!(app.focused(|card| &card.third));
    app.press("tab");
    assert!(app.focused(|card| &card.deny));
    app.press("shift-tab");
    app.press("enter");
    assert_eq!(app.question(), "Make this the new normal?");
    assert!(app.focused(|card| &card.back));
    // Four fields, the main button and back again.
    for _ in 0..5 {
        app.press("shift-tab");
        assert!(!app.focused(|card| &card.back));
    }
    app.press("shift-tab");
    assert!(app.focused(|card| &card.back));
}

#[gpui_kit::test]
fn every_part_has_a_name(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    let tree = app.tree();
    let card = "Let Claude Code create web-preview? To preview the checkout page. Asked at 10:47.";
    assert_eq!(labels(&tree, "Dialog"), [card]);
    let groups = labels(&tree, "Group");
    // An amount and its normal are one phrase.
    let amounts = "Memory: 2 GiB. Normal: 1 GiB.";
    assert!(groups.iter().any(|text| text.contains(amounts)));
    let exact = "Exact request: sample_tool, name value, secret hidden";
    assert!(groups.iter().any(|text| text == exact), "{groups:?}");
    assert_eq!(labels(&tree, "ListItem").len(), 4);
    app.click("request-third");
    let tree = app.tree();
    let fields = labels(&tree, "TextInput");
    assert_eq!(
        fields,
        [
            "Containers together, As before",
            "CPUs together, As before",
            "Memory together, GiB, Was 3 GiB",
            "Disk together, GiB, As before",
        ]
    );
    let unnamed = nodes(&tree).into_iter().filter(|node| {
        let role = node["role"].as_str().unwrap_or_default();
        let named = ["Button", "Dialog", "Heading", "ListItem", "TextInput"];
        named.contains(&role) && node["label"].as_str().is_none_or(str::is_empty)
    });
    assert_eq!(unnamed.count(), 0);
}

#[gpui_kit::test]
fn only_the_middle_scrolls_in_a_small_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    let whole = app.bounds("request-card").unwrap();
    assert!(!app.card.read_with(app.w, |card, _| card.scrolls));
    for (width, height) in [(800., 540.), (420., 420.)] {
        app.resize(width, height);
        assert!(app.card.read_with(app.w, |card, _| card.scrolls));
        let card = app.bounds("request-card").unwrap();
        assert!(card.size.height < whole.size.height);
        let window = Bounds::new(Default::default(), size(px(width), px(height)));
        for name in ["request-third", "request-deny", "request-approve"] {
            let part = app.bounds(name).expect(name);
            assert!(part.is_contained_within(&card), "{name} at {width}");
            assert!(part.is_contained_within(&window), "{name} at {width}");
        }
        let before = app.bounds("request-exact").unwrap();
        app.press("end");
        assert!(app.bounds("request-exact").unwrap().top() < before.top());
        let middle = app.bounds("request-middle").unwrap();
        let exact = app.bounds("request-exact").unwrap();
        assert!(exact.bottom() <= middle.bottom());
        app.press("home");
        assert_eq!(app.bounds("request-exact").unwrap(), before);
    }
    app.resize(1000., 900.);
    assert_eq!(app.bounds("request-card").unwrap(), whole);
}

/// The longest names that Incus allows, and the longest reason.
#[gpui_kit::test]
fn long_texts_hide_nothing_and_stay_inside(cx: &mut TestAppContext) {
    let name = "a".repeat(63);
    let long = create(Container {
        project: name.clone(),
        name: name.clone(),
        purpose: "long ".repeat(60),
        ..container()
    });
    let mut app = App::new(cx, long);
    for (width, height) in [(1280., 820.), (960., 640.), (800., 540.), (420., 540.)] {
        app.resize(width, height);
        app.press("home");
        let card = app.bounds("request-card").unwrap();
        let middle = app.bounds("request-middle").unwrap();
        assert!(middle.size.width <= card.size.width);
        for name in ["request-third", "request-deny", "request-approve"] {
            let part = app.bounds(name).expect(name);
            assert!(part.is_contained_within(&card), "{name} at {width}");
        }
        // In lines of 20, so that the time at its end is there too.
        let about = app.bounds("request-about").unwrap();
        assert!(about.size.height >= px(80.), "{about:?} at {width}");
        for part in ["request-question", "request-about", "request-reason"] {
            let part = app.bounds(part).unwrap();
            assert!(part.left() >= card.left() && part.right() <= card.right());
        }
        let reason = app.bounds("request-reason").unwrap();
        assert!(about.bottom() <= reason.top(), "at {width}");
    }
    let tree = app.tree();
    let about = labels(&tree, "Paragraph");
    let end = "long… Asked at 10:47.";
    assert!(about.iter().any(|text| text.ends_with(end)), "{about:?}");
}

/// The line and its space take room themselves. They must not keep the line
/// there, or switch it on and off for ever.
#[gpui_kit::test]
fn the_line_above_the_choices_depends_only_on_the_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    let whole = f32::from(app.bounds("request-card").unwrap().size.height);
    for more in 20..60 {
        let mut seen = Vec::new();
        for from in [540., 2000.] {
            app.resize(1000., from);
            app.resize(1000., whole + more as f32);
            for _ in 0..3 {
                app.tree();
                seen.push(app.card.read_with(app.w, |card, _| card.scrolls));
            }
        }
        // The card keeps 20 free above and below.
        assert_eq!(seen, [more < 40; 6], "{more}");
    }
}

/// A page with a control, and the card over it.
struct Page(Entity<Card>, FocusHandle);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let control = gpui_kit::div().id("control").size(px(20.));
        gpui_kit::div()
            .size_full()
            .child(control.track_focus(&self.1))
            .child(self.0.clone())
    }
}

#[gpui_kit::test]
fn tab_does_not_leave_the_card(cx: &mut TestAppContext) {
    let app = App::new(cx, create(container()));
    let (card, w) = (app.card, app.w);
    let mut behind = None;
    w.update(|window, cx| {
        let control = cx.focus_handle().tab_stop(true);
        behind = Some(control.clone());
        let page = cx.new(|_| Page(card.clone(), control));
        window.replace_root(cx, |window, cx| Root::new(page, window, cx));
    });
    let behind = behind.unwrap();
    tree(w);
    w.update(|window, cx| {
        let deny = card.read(cx).deny.clone();
        window.focus(&deny, cx);
    });
    for key in ["tab"; 5].into_iter().chain(["shift-tab"; 5]) {
        activate(w, key);
        tree(w);
        assert!(!w.update(|window, _| behind.is_focused(window)), "{key}");
    }
}

#[gpui_kit::test]
fn a_field_comes_into_view_with_what_is_wrong(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.resize(800., 540.);
    app.click("request-third");
    let within = |app: &mut App, name: &'static str| {
        let part = app.bounds(name).unwrap();
        let middle = app.bounds("request-middle").unwrap();
        assert!(part.is_contained_within(&middle), "{part:?} {middle:?}");
    };
    // The last field, over the main button.
    app.press("tab");
    app.press("tab");
    app.tree();
    within(&mut app, "total-Containers");
    within(&mut app, "request-hint");
    // Also after the owner has scrolled away from it.
    app.update(|card, _, cx| {
        card.scroll.set_offset(Default::default());
        cx.notify();
    });
    app.press("delete");
    app.w.simulate_input("1");
    let said = announced(&app.tree());
    assert!(said.starts_with("Containers: at least 3."), "{said}");
    within(&mut app, "total-Containers");
    within(&mut app, "request-hint");
}

#[gpui_kit::test]
fn a_press_beside_the_card_does_nothing(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    app.w
        .simulate_click(gpui_kit::point(px(5.), px(5.)), Modifiers::default());
    app.tree();
    assert!(app.left.borrow().is_empty() && app.calls().is_empty());
    assert!(app.focused(|card| &card.deny));
}

impl App<'_> {
    /// Something that has the focus.
    fn elsewhere(&mut self) -> FocusHandle {
        self.w.update(|window, cx| {
            let elsewhere = cx.focus_handle().tab_stop(true);
            window.focus(&elsewhere, cx);
            elsewhere
        })
    }

    /// Another card for the same host, over a page with this control.
    fn open_over(&mut self, control: &FocusHandle, request: Request, place: Place) {
        let (first, left) = (self.card.clone(), self.left.clone());
        self.card = self.w.update(|window, cx| {
            let host = first.read(cx).host.clone();
            let card = cx.new(|cx| Card::new(request, host, place, window, cx));
            card.update(cx, |card, _| card.zone = TimeZone::UTC);
            cx.subscribe(&card, move |_, event, _| left.borrow_mut().push(*event))
                .detach();
            let page = cx.new(|_| Page(card.clone(), control.clone()));
            window.replace_root(cx, |window, cx| Root::new(page, window, cx));
            card
        });
        self.tree();
    }

    fn has_focus(&mut self, handle: &FocusHandle) -> bool {
        self.w.update(|window, _| handle.is_focused(window))
    }
}

/// Where the focus was before the card, it is again after it.
#[gpui_kit::test]
fn the_focus_returns_when_the_card_closes(cx: &mut TestAppContext) {
    let full = wants(Wants::NoMoreProjects {
        claim: claim("billing"),
        most: 64,
    });
    type Close = fn(&mut App);
    let closes: [(Request, Place, Left, Close); 8] = [
        (create(container()), Place::Window, Left::Closed, |app| {
            app.press("escape");
        }),
        (create(container()), Place::MenuBar, Left::Closed, |app| {
            app.press("enter");
            app.reply(Outcome::Done);
        }),
        // The answer goes on, and the card is closed.
        (create(container()), Place::Window, Left::Closed, |app| {
            app.press("enter");
            app.press("escape");
        }),
        (create(container()), Place::Window, Left::Closed, |app| {
            app.update(|card, window, cx| card.end("sample", End::Time, window, cx));
            app.press("enter");
        }),
        // From a field of the second step.
        (create(container()), Place::Window, Left::Closed, |app| {
            app.click("request-third");
            app.press("shift-tab");
            app.press("escape");
        }),
        (open(), Place::Window, Left::Closed, |app| {
            app.click("request-approve");
            app.reply(Outcome::Opening(opening()));
            app.pass(1);
            app.press("enter");
            assert!(app.calls().contains(&Call::Cancel));
        }),
        (
            create(container()),
            Place::MenuBar,
            Left::ForWindow,
            |app| {
                app.click("request-third");
            },
        ),
        (full, Place::Window, Left::ForProjects, |app| {
            app.click("request-approve");
        }),
    ];
    for (index, (request, place, left, close)) in closes.into_iter().enumerate() {
        let mut app = App::new(cx, request.clone());
        let control = app.elsewhere();
        app.open_over(&control, request, place);
        assert!(app.focused(|card| &card.deny), "{index}");
        close(&mut app);
        assert_eq!(*app.left.borrow(), [left], "{index}");
        assert!(app.has_focus(&control), "{index}");
    }
}

/// What took the focus from the card keeps it, for example another window or a
/// question that the app asks meanwhile.
#[gpui_kit::test]
fn a_card_that_closes_takes_no_focus_from_elsewhere(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    let control = app.elsewhere();
    app.open_over(&control, create(container()), Place::Window);
    app.click("request-approve");
    let elsewhere = app.elsewhere();
    app.reply(Outcome::Done);
    assert_eq!(*app.left.borrow(), [Left::Closed]);
    assert!(app.has_focus(&elsewhere));
}

/// The third choice of the menu bar: the panel's card goes, and one in the
/// window has the second step. After that the focus is where it first was.
#[gpui_kit::test]
fn the_new_normal_goes_on_in_the_window(cx: &mut TestAppContext) {
    let mut app = App::new(cx, create(container()));
    let control = app.elsewhere();
    app.open_over(&control, create(container()), Place::MenuBar);
    app.press("shift-tab");
    app.press("enter");
    assert_eq!(*app.left.borrow(), [Left::ForWindow]);
    app.open_over(&control, create(container()), Place::Window);
    app.update(|card, window, cx| card.show_normal(window, cx));
    assert_eq!(app.question(), "Make this the new normal?");
    assert!(app.focused(|card| &card.back));
    assert_eq!(app.bounds("request-card").unwrap().size.width, px(540.));
    app.press("escape");
    assert!(app.has_focus(&control));
    assert!(app.calls().is_empty());
}

/// Every text on what is behind it, and the ring on the card.
#[gpui_kit::test]
fn every_color_of_the_card_reads(cx: &mut TestAppContext) {
    use crate::theme::{self, Material, contrast};
    cx.update(crate::initialize);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        for material in [Material::Solid, Material::Contrast] {
            cx.update(|cx| {
                cx.set_global(material);
                theme::apply(cx, mode, None);
                let p = palette(cx);
                let mut pairs = vec![
                    (p.text, p.surface),
                    (p.secondary, p.surface),
                    // A total that is wrong.
                    (p.denied.text, p.surface),
                    // What was normal before.
                    (
                        crate::card::ASK[usize::from(mode.is_dark())].text,
                        p.surface,
                    ),
                    // The third choice under the pointer.
                    (p.text, p.hover),
                    (p.secondary, p.hover),
                    // The third choice while an answer is on its way.
                    (p.secondary, p.sidebar),
                ];
                for tone in view::tones(p, cx) {
                    pairs.extend([tone.text, p.text, p.secondary].map(|text| (text, tone.fill)));
                }
                for (text, fill) in pairs {
                    let ratio = contrast(text, fill);
                    assert!(ratio >= 4.5, "{mode:?} {text:06x} on {fill:06x}: {ratio}");
                }
                assert!(contrast(p.focus, p.surface) >= 3., "{mode:?}");
            });
        }
    }
}

/// The shared palette has no colors for a question or an exact request.
#[test]
fn the_card_has_the_colors_of_the_tokens() {
    use crate::theme::contrast;
    let tokens = include_str!("../../assets/tokens.json");
    let tokens: serde_json::Value = serde_json::from_str(tokens).unwrap();
    let tokens = tokens["color"]["tokens"].as_array().unwrap();
    let color = |name: &str, mode: &str| {
        let token = tokens.iter().find(|token| token["name"] == name).unwrap();
        let hex = token["value"][mode].as_str().unwrap();
        u32::from_str_radix(&hex[1..], 16).unwrap()
    };
    for (index, mode) in ["light", "dark"].into_iter().enumerate() {
        let (ask, code) = (crate::card::ASK[index], view::CODE[index]);
        assert_eq!(ask.text, color("ask", mode));
        assert_eq!(ask.fill, color("ask-tint", mode));
        assert_eq!(code.fill, color("code", mode));
        assert_eq!(code.text, color("on-code", mode));
        assert_eq!(code.muted, color("code-muted", mode));
        assert_eq!(code.flag, color("code-flag", mode));
        for text in [code.text, code.muted, code.flag] {
            assert!(contrast(text, code.fill) >= 4.5, "{mode}");
        }
        let texts = [ask.text, color("ink", mode), color("muted", mode)];
        for text in texts {
            assert!(contrast(text, ask.fill) >= 4.5, "{mode}");
        }
    }
}
