//! What the card says, as data. The view draws it, and a test reads it.
use super::{
    Answer, Container, End, Exact, News, Opening, Over, Place, Request, Size, Source, Step, Wants,
    Why,
    totals::{Field, GIB, Image, Normal, Problem, Proposal, Totals},
};
use crate::icons;
use gpui_kit::assets::IconName;
use jiff::{ToSpan, ZonedDateTime, tz::TimeZone};
use observation::visible;
use std::time::SystemTime;

pub(super) const DENY: &str = "Deny";
pub(super) const BACK: &str = "Back";
pub(super) const CLOSE: &str = "Close";
pub(super) const CANCEL: &str = "Cancel";
pub(super) const AGAIN: &str = "Try again";
pub(super) const CHECK: &str = "Check again";
pub(super) const SENDING: &str = "Sending your answer.";
pub(super) const CHECKING: &str = "Checking what became of the request.";
pub(super) const NEAR: &str = "One minute is left to answer.";
/// Instead of a value that nobody sees here.
pub(super) const HIDDEN: &str = "hidden";
pub(super) const EACH: &str = "Each container";
const ASKS: &str = "Macus still asks you each time.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Picture {
    /// An empty place, for a project.
    Place,
    /// A container that waits for an answer.
    Waiting,
    /// A container that is there.
    Container,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Ask,
    Fine,
    Warning,
    Plain,
}

/// What a request goes beyond: what it wants, and what is normal.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Row {
    pub name: String,
    pub wants: String,
    pub normal: String,
}

/// One thing in the box.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Item {
    pub icon: IconName,
    pub title: String,
    pub text: String,
    pub rows: Vec<Row>,
}

/// The box above everything else.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Reason {
    pub tone: Tone,
    pub items: Vec<Item>,
}

impl Reason {
    fn new(tone: Tone, icon: IconName, title: impl Into<String>, text: impl Into<String>) -> Self {
        let item = Item {
            icon,
            title: title.into(),
            text: text.into(),
            rows: Vec::new(),
        };
        Self {
            tone,
            items: vec![item],
        }
    }

    /// For assistive technology. Each amount stands with its normal.
    pub(super) fn said(&self) -> String {
        let mut said = Vec::new();
        for item in &self.items {
            said.push(format!("{}.", item.title));
            said.push(item.text.clone());
            for Row {
                name,
                wants,
                normal,
            } in &item.rows
            {
                said.push(format!("{name}: {wants}. {normal}."));
            }
        }
        said.retain(|part| !part.is_empty());
        said.join(" ")
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Point {
    pub icon: IconName,
    pub title: String,
    pub text: String,
}

fn point(icon: IconName, title: impl Into<String>, text: impl Into<String>) -> Point {
    Point {
        icon,
        title: title.into(),
        text: text.into(),
    }
}

/// The first step: the request.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Face {
    pub picture: Picture,
    pub question: String,
    pub about: String,
    /// Above the reason.
    pub news: Option<Reason>,
    pub reason: Option<Reason>,
    pub points: Vec<Point>,
    pub exact: Option<Exact>,
    /// The third choice, and what it leads to.
    pub third: Option<[String; 2]>,
    pub note: String,
    /// The main button.
    pub main: &'static str,
}

/// When the owner looks, and where.
#[derive(Clone, Debug)]
pub(super) struct Moment {
    pub now: SystemTime,
    pub zone: TimeZone,
}

impl Moment {
    fn local(&self, at: SystemTime) -> Option<ZonedDateTime> {
        let at = jiff::Timestamp::try_from(at).ok()?;
        Some(at.to_zoned_datetime(self.zone.clone()))
    }

    /// Such as 10:47:31.
    pub(super) fn second(&self, at: SystemTime) -> String {
        let at = self.local(at);
        at.map_or_else(String::new, |at| at.strftime("%H:%M:%S").to_string())
    }

    /// Such as 10:52.
    fn minute(&self, at: SystemTime) -> String {
        let at = self.local(at);
        at.map_or_else(
            || "an unknown time".into(),
            |at| at.strftime("%H:%M").to_string(),
        )
    }

    /// Such as 18 December, with the year if it is another one.
    fn day(&self, at: SystemTime) -> String {
        let (Some(at), Some(now)) = (self.local(at), self.local(self.now)) else {
            return "an unknown day".into();
        };
        let format = match at.year() == now.year() {
            true => "%-d %B",
            false => "%-d %B %Y",
        };
        at.strftime(format).to_string()
    }

    /// Such as at 10:47, or on 12 December at 10:47.
    fn past(&self, at: SystemTime) -> String {
        let (Some(local), Some(now)) = (self.local(at), self.local(self.now)) else {
            return "at an unknown time".into();
        };
        let time = local.strftime("%H:%M");
        if local.date() == now.date() {
            return format!("at {time}");
        }
        if now.date().checked_sub(1.day()).ok() == Some(local.date()) {
            return format!("yesterday at {time}");
        }
        format!("on {} at {time}", self.day(at))
    }

    /// Such as 10:52, or 10:47 tomorrow.
    fn future(&self, at: SystemTime) -> String {
        let (Some(local), Some(now)) = (self.local(at), self.local(self.now)) else {
            return "an unknown time".into();
        };
        let time = local.strftime("%H:%M");
        if local.date() == now.date() {
            return time.to_string();
        }
        if now.date().checked_add(1.day()).ok() == Some(local.date()) {
            return format!("{time} tomorrow");
        }
        format!("{time} on {}", self.day(at))
    }
}

const MIB: u64 = 1 << 20;

/// Exact, or rounded up to whole MiB.
fn size(bytes: u64) -> String {
    let tenths = u128::from(bytes) * 10;
    if bytes >= GIB && tenths.is_multiple_of(GIB.into()) {
        let tenths = tenths / u128::from(GIB);
        return match tenths % 10 {
            0 => format!("{} GiB", tenths / 10),
            rest => format!("{}.{rest} GiB", tenths / 10),
        };
    }
    format!("{} MiB", bytes.div_ceil(MIB))
}

/// Always exact, for what the owner agrees to.
fn exact_size(bytes: u64) -> String {
    if bytes.is_multiple_of(MIB) {
        return size(bytes);
    }
    let digits = bytes.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    format!("{text} bytes")
}

fn cpus(count: u64) -> String {
    match count {
        1 => "1 CPU".into(),
        count => format!("{count} CPUs"),
    }
}

fn containers(count: u64) -> String {
    match count {
        0 => "no containers".into(),
        1 => "1 container".into(),
        count => format!("{count} containers"),
    }
}

/// Such as 2 CPUs, 2 GiB of memory and 10 GiB of disk.
fn whole(wants: Size) -> String {
    let of = |bytes: Option<u64>, what: &str| match bytes {
        Some(bytes) => format!("{} of {what}", size(bytes)),
        None => format!("no limit on {what}"),
    };
    let cpus = wants.cpus.map_or("no limit on CPUs".into(), cpus);
    let (memory, disk) = (of(wants.memory, "memory"), of(wants.disk, "disk"));
    format!("{cpus}, {memory} and {disk}")
}

fn together(now: Totals) -> String {
    whole(Size {
        cpus: Some(now.cpus),
        memory: Some(now.memory),
        disk: Some(now.disk),
    })
}

/// Such as a, b, c and 2 more.
fn list(names: &[String]) -> String {
    const SHOWN: usize = 3;
    let shown = names.iter().take(SHOWN).map(String::as_str).map(brief);
    let mut shown: Vec<_> = shown.collect();
    let last = match names.len() - shown.len() {
        0 => shown.pop().unwrap_or_default(),
        more => format!("{more} more"),
    };
    match shown.is_empty() {
        true => last,
        false => format!("{} and {last}", shown.join(", ")),
    }
}

/// Such as acme/shop or the folder notes.
fn source(from: &Source) -> String {
    match from {
        Source::Repository(address) => brief(address),
        Source::Folder(name) => format!("the folder {}", brief(name)),
    }
}

/// The name of an agent, a project or a container is other people's input.
pub(super) fn question(request: &Request) -> String {
    let agent = brief(&request.agent);
    match &request.wants {
        Wants::OpenProject { .. } | Wants::NoMoreProjects { .. } => {
            format!("Open a project for {agent}?")
        }
        Wants::ReopenProject { claim, .. } => {
            format!("Open {} again for {agent}?", brief(&claim.project))
        }
        Wants::JoinProject { owner, .. } => {
            format!("Let {agent} into {}’s project?", brief(owner))
        }
        Wants::CreateContainer(container) => {
            format!("Let {agent} create {}?", brief(&container.name))
        }
        Wants::Unreadable => "This request can’t be shown".into(),
    }
}

/// Keeps two words in one line where a text is drawn.
const TOGETHER: &str = "\u{a0}";

/// For drawing. The name of an agent stays in one line.
pub(super) fn with_names(question: &str, request: &Request) -> String {
    let owner = match &request.wants {
        Wants::JoinProject { owner, .. } => Some(owner),
        _ => None,
    };
    let names = [Some(&request.agent), owner].into_iter().flatten();
    names
        .map(String::as_str)
        .map(brief)
        .filter(|name| name.split_whitespace().count() > 1)
        .fold(question.to_owned(), |text, name| {
            text.replace(&name, &name.replace(' ', TOGETHER))
        })
}

/// For drawing. The time at the end stays with its **at**.
pub(super) fn with_time(mut about: String) -> String {
    if let Some(at) = about.rfind(" at ") {
        about.replace_range(at + 3..at + 4, TOGETHER);
    }
    about
}

pub(super) fn picture(wants: &Wants) -> Picture {
    match wants {
        // An empty place says nothing about what it would be for.
        Wants::OpenProject { .. } | Wants::NoMoreProjects { .. } | Wants::Unreadable => {
            Picture::Place
        }
        Wants::ReopenProject { .. } | Wants::JoinProject { .. } => Picture::Container,
        Wants::CreateContainer(_) => Picture::Waiting,
    }
}

/// None if the app cannot read what the agent asks.
pub(super) fn face(
    request: &Request,
    place: Place,
    news: Option<News>,
    at: &Moment,
) -> Option<Face> {
    let mut face = plain(request, place, at)?;
    // The new amounts say what changed.
    if news == Some(News::Normal)
        && let Some(reason) = &mut face.reason
        && let Some(above) = reason.items.iter_mut().find(|item| !item.rows.is_empty())
    {
        above.title = NORMAL_CHANGED.into();
        above.text = "Nothing was approved. This goes beyond it now:".into();
    } else {
        face.news = news.map(self::news);
    }
    Some(face)
}

fn plain(request: &Request, place: Place, at: &Moment) -> Option<Face> {
    let agent = brief(&request.agent);
    let asked = format!("Asked {}.", at.past(request.asked));
    let project = |main, reason, points: Vec<Point>, about: String| Face {
        picture: picture(&request.wants),
        question: question(request),
        about: format!("{about} {asked}"),
        news: None,
        reason,
        points,
        exact: request.exact.clone(),
        third: None,
        note: format!("Waits until {}.", at.future(request.ends)),
        main,
    };
    let claims = |from: &Source| {
        let icon = match from {
            Source::Repository(_) => icons::REPOSITORY,
            Source::Folder(_) => icons::PROJECT,
        };
        point(
            icon,
            format!("{agent} says it works in {}", source(from)),
            "Macus can’t check this",
        )
    };
    let alone = || {
        point(
            icons::PRIVATE,
            "It gets nothing in your other projects",
            "Your other agents don’t see this one",
        )
    };
    let face = match &request.wants {
        Wants::Unreadable => return None,
        Wants::OpenProject { claim } => project(
            "Open it",
            None,
            vec![
                claims(&claim.source),
                point(
                    icons::PROJECT,
                    format!("The project will be called {}", brief(&claim.project)),
                    "It starts empty, and the name stays",
                ),
                point(
                    icons::ASK,
                    format!("{agent} can look there and ask for containers"),
                    "You still approve each one",
                ),
                alone(),
            ],
            format!("For {}.", source(&claim.source)),
        ),
        Wants::NoMoreProjects { claim, most } => project(
            "Show projects",
            Some(Reason::new(
                Tone::Warning,
                icons::PROJECT,
                "Close a project first",
                format!("{most} projects are open, and that is the most Macus can have."),
            )),
            vec![claims(&claim.source)],
            format!("For {}.", source(&claim.source)),
        ),
        Wants::ReopenProject {
            claim,
            closed,
            containers: left,
        } => {
            let name = brief(&claim.project);
            let (inside, can) = match left {
                0 => (
                    "It comes back empty.".into(),
                    format!("{agent} can look there and ask for containers"),
                ),
                1 => (
                    "It comes back with the 1 container that is still in it.".into(),
                    format!("{agent} can see it and ask for more"),
                ),
                left => (
                    format!("It comes back with the {left} containers that are still in it."),
                    format!("{agent} can see them and ask for more"),
                ),
            };
            project(
                "Open it again",
                Some(Reason::new(
                    Tone::Ask,
                    icons::PROJECT,
                    format!("You closed {name} on {}", at.day(*closed)),
                    inside,
                )),
                vec![
                    claims(&claim.source),
                    point(icons::ASK, can, "You still approve each new one"),
                    alone(),
                ],
                format!("For {}.", source(&claim.source)),
            )
        }
        Wants::JoinProject {
            project: name,
            repository,
            owner,
            containers: there,
        } => {
            let (name, owner) = (brief(name), brief(owner));
            let has = containers(there.len() as u64);
            let has = match there.is_empty() {
                true => format!("It has {has} yet."),
                false => format!("It has {has}: {}.", list(there)),
            };
            project(
                "Let it join",
                Some(Reason::new(
                    Tone::Warning,
                    icons::SEES,
                    format!("{agent} could then see everything in {name}"),
                    has,
                )),
                vec![
                    claims(&Source::Repository(repository.clone())),
                    point(
                        icons::ASK,
                        format!("It can ask for containers in {name} too"),
                        "You still approve each one",
                    ),
                    point(
                        icons::AGENTS,
                        format!("{owner} keeps its access"),
                        format!("You can take {agent} out again at any time"),
                    ),
                ],
                format!("{agent} wants to join {name}."),
            )
        }
        Wants::CreateContainer(container) => {
            let third = request.proposal().map(|_| {
                let new = match container.normal() {
                    Some(_) => "new normal",
                    None => "normal",
                };
                let shows = match place {
                    Place::Window => "Shows you all of it first.",
                    Place::MenuBar => "Opens Macus to show you all of it.",
                };
                [
                    format!("Approve and make this the {new}…"),
                    format!("{shows} {ASKS}"),
                ]
            });
            // Not true for the third choice.
            let once = match third {
                Some(_) => "",
                None => "Works once. ",
            };
            Face {
                picture: picture(&request.wants),
                question: question(request),
                about: match brief(&container.purpose).trim() {
                    "" => asked,
                    cut if cut.ends_with('…') => format!("{cut} {asked}"),
                    purpose => format!("{}. {asked}", purpose.trim_end_matches('.')),
                },
                news: None,
                reason: Some(why(&agent, container, at)),
                points: about_container(container, at),
                exact: request.exact.clone(),
                third,
                note: format!("{once}{}", ends(request, at)),
                main: "Approve once",
            }
        }
    };
    Some(face)
}

fn ends(request: &Request, at: &Moment) -> String {
    format!("Ends at {}.", at.future(request.ends))
}

/// Why Macus asks about this container: every reason, the most serious first.
/// One warning makes all of it a warning.
fn why(agent: &str, container: &Container, at: &Moment) -> Reason {
    let mut reasons = container.why.iter().collect::<Vec<_>>();
    reasons.sort_by_key(|why| match why {
        Why::Hidden(_) => 0,
        Why::LittleMemory => 1,
        Why::LittleDisk => 2,
        Why::Unknown(_) => 3,
        Why::Restricted(_) => 4,
        Why::NoTotal(_) => 5,
        Why::Above(_) => 6,
        Why::NoNormal => 7,
    });
    let reasons = reasons.into_iter();
    let whole = reasons.map(|why| because(why, agent, container, at));
    let whole = whole.reduce(|mut whole, next| {
        if next.tone == Tone::Warning {
            whole.tone = Tone::Warning;
        }
        whole.items.extend(next.items);
        whole
    });
    whole.unwrap_or_else(|| {
        Reason::new(
            Tone::Fine,
            icons::DONE,
            "Inside your normal",
            "Later, this could run without a question. For now Macus asks you each time.",
        )
    })
}

fn because(why: &Why, agent: &str, container: &Container, at: &Moment) -> Reason {
    let project = brief(&container.project);
    let ask = |title: String, text: String| Reason::new(Tone::Ask, icons::ASK, title, text);
    let warn = |icon, title: &str, text| Reason::new(Tone::Warning, icon, title, text);
    let little = |icon, what: &str, wants: Option<u64>| {
        let wants = match wants {
            Some(wants) => format!("may use up to {}", size(wants)),
            None => "has no limit".into(),
        };
        warn(
            icon,
            &format!("Little {what} is free now"),
            format!("This container {wants}. Containers can then get slow or stop."),
        )
    };
    match why {
        Why::Hidden(settings) => {
            let one = settings.len() == 1;
            let hidden = match one {
                true => format!("The value of {} is hidden.", list(settings)),
                false => format!("The values of {} are hidden.", list(settings)),
            };
            let runs = |name: &String| {
                let name = name.strip_prefix("user.").unwrap_or(name);
                matches!(name, "cloud-init.user-data" | "cloud-init.vendor-data")
            };
            let runs = match settings.iter().any(runs) {
                true if one => " It can run commands when the container starts.",
                true => " They can run commands when the container starts.",
                false => "",
            };
            warn(
                icons::HIDDEN,
                "Macus can’t show you everything",
                format!("{hidden}{runs}"),
            )
        }
        Why::LittleMemory => little(icons::MEMORY, "memory", container.size.memory),
        Why::LittleDisk => little(icons::DISK, "disk", container.size.disk),
        Why::Unknown(name) => warn(
            icons::WARNING,
            "Macus asks for a reason that this app doesn’t know",
            format!("Macus calls it {}.", brief(name)),
        ),
        Why::Restricted(settings) => {
            let could = match &settings[..] {
                [one] if one == NESTING => "It could run containers of its own.".into(),
                _ => format!("It wants {}.", list(settings)),
            };
            ask(
                "Always asks".into(),
                format!("{could} A setting like that is never part of a normal."),
            )
        }
        Why::NoTotal(unlimited) => {
            let has = if *unlimited == 1 { "has" } else { "have" };
            ask(
                format!("The total of {project} isn’t known"),
                format!(
                    "{} in {project} {has} no limit, so Macus can’t add them up.",
                    containers(*unlimited)
                ),
            )
        }
        Why::Above(normal) => {
            let rows = beyond(container, normal, at);
            let text = match rows.is_empty() {
                true => "It is not the same as what you made normal.",
                false => "",
            };
            let mut reason = ask("Goes beyond your normal".into(), text.into());
            reason.items[0].rows = rows;
            reason
        }
        Why::NoNormal => ask(
            "No normal yet".into(),
            match container.now.containers {
                0 => format!("This is the first container that {agent} wants in {project}."),
                _ => format!("{agent} has no normal in {project} yet."),
            },
        ),
    }
}

/// Lets a container run containers of its own.
const NESTING: &str = "security.nesting";

/// Only what is more than normal, or another image.
fn beyond(container: &Container, normal: &Normal, at: &Moment) -> Vec<Row> {
    let project = brief(&container.project);
    let (each, totals) = (normal.each, normal.totals);
    let row = |name: String, wants: Option<u64>, normal: u64, words: fn(u64) -> String| {
        wants.is_none_or(|wants| wants > normal).then(|| Row {
            name,
            wants: wants.map_or("No limit".into(), words),
            normal: format!("Normal: {}", words(normal)),
        })
    };
    let count = |n: u64| n.to_string();
    let wants = container.size;
    let one = [
        row("CPUs".into(), wants.cpus, each.cpus, count),
        row("Memory".into(), wants.memory, each.memory, size),
        row("Disk".into(), wants.disk, each.disk, size),
        another(&container.image, &normal.images, at).map(|[wants, normal]| Row {
            name: "Image".into(),
            wants,
            normal: format!("Normal: {normal}"),
        }),
    ];
    let all = |what: &str| format!("{what} of all containers in {project}");
    let mut together = Vec::new();
    // Without a limit there is no total.
    let known = !container
        .why
        .iter()
        .any(|why| matches!(why, Why::NoTotal(_)));
    if let Some(wants) = wants.limits().filter(|_| known) {
        let after = container.now.with(wants);
        together.extend([
            row(all("CPUs"), Some(after.cpus), totals.cpus, count),
            row(all("Memory"), Some(after.memory), totals.memory, size),
            row(all("Disk"), Some(after.disk), totals.disk, size),
        ]);
    }
    let number = container.now.containers.saturating_add(1);
    together.push(row(
        format!("Containers in {project}"),
        Some(number),
        totals.containers,
        count,
    ));
    one.into_iter().chain(together).flatten().collect()
}

/// Says in few words how an image differs from those that are normal.
fn another(image: &Image, normal: &[Image], at: &Moment) -> Option<[String; 2]> {
    if normal.contains(image) {
        return None;
    }
    let normal = match normal {
        [one] => one,
        many => {
            let release = many.iter().any(|normal| normal.release == image.release);
            let wants = match release {
                true => at.day(image.made),
                false => brief(&image.release),
            };
            let normal = match many.len() {
                0 => "none".into(),
                count => format!("{count} others"),
            };
            return Some([wants, normal]);
        }
    };
    let days = [image, normal].map(|image| at.day(image.made));
    match () {
        _ if image.digest == normal.digest => None,
        _ if image.release != normal.release => {
            Some([brief(&image.release), brief(&normal.release)])
        }
        _ if days[0] != days[1] => Some(days),
        _ => Some(["Another one".into(), days[1].clone()]),
    }
}

fn about_container(container: &Container, at: &Moment) -> Vec<Point> {
    let project = brief(&container.project);
    let system = brief(&container.image.system);
    let article = match system.starts_with(|c: char| "AEIOUaeiou".contains(c)) {
        true => "An",
        false => "A",
    };
    let mut points = vec![point(
        icons::THIS_MAC,
        format!("{article} {system} container on This Mac"),
        format!(
            "In {project}, with {}. The image is from {}.",
            whole(container.size),
            at.day(container.image.made)
        ),
    )];
    if container.contained {
        points.push(point(
            icons::PROJECT,
            "It can’t see your files",
            "It writes only to its own disk",
        ));
        points.push(point(
            icons::NETWORK,
            "It can reach the internet and your other containers",
            "Nothing is published",
        ));
    }
    let now = container.now;
    let unlimited = container.why.iter().find_map(|why| match why {
        Why::NoTotal(unlimited) => Some(*unlimited),
        _ => None,
    });
    let (has, about) = match now.containers {
        0 => (
            "no containers yet".into(),
            match &container.opened {
                Some((when, from)) => {
                    format!("You opened it {}, for {}", at.past(*when), source(from))
                }
                None => "This would be the first".into(),
            },
        ),
        count => (
            format!("{} now", containers(count)),
            match (count, unlimited) {
                (1, Some(_)) => "It has no limit".into(),
                (_, Some(1)) => "1 of them has no limit".into(),
                (_, Some(unlimited)) => format!("{unlimited} of them have no limit"),
                (1, None) => format!("It has {}", together(now)),
                (_, None) => format!("Together {}", together(now)),
            },
        ),
    };
    points.push(point(
        icons::INSTANCE,
        format!("{project} has {has}"),
        about,
    ));
    let nests = |why: &Why| matches!(why, Why::Restricted(all) if all.iter().any(|s| s == NESTING));
    if container.why.iter().any(nests) {
        points.push(point(
            icons::NESTING,
            "It can run containers of its own",
            format!("That’s what {NESTING} does"),
        ));
    }
    points
}

// The second step

/// A limit of each container: what it is up to, and what it was. The images
/// have a line each.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Limit {
    pub name: &'static str,
    pub lines: Vec<(String, Option<String>)>,
}

/// The images that become normal, and which of them are new.
fn images(new: &[Image], before: Option<&Normal>, at: &Moment) -> Limit {
    let day = |image: &Image| format!("{} from {}", brief(&image.release), at.day(image.made));
    let mut lines = Vec::from_iter(new.iter().enumerate().map(|(i, image)| {
        let others = new.iter().enumerate().filter(|(other, _)| *other != i);
        let others = others.map(|(_, other)| other);
        let twins = others.filter(|other| day(other) == day(image));
        // As much of the fingerprint as tells them apart.
        let differs = twins.map(|twin| {
            let both = image.fingerprint().chars().zip(twin.fingerprint().chars());
            both.take_while(|(a, b)| a == b).count() + 1
        });
        let text = match differs.max() {
            Some(differs) => {
                let part = image.fingerprint().chars().take(differs.max(12));
                format!("{}, {}", day(image), exact(&String::from_iter(part)))
            }
            None => day(image),
        };
        let is_new = before.is_some_and(|before| !before.images.contains(image));
        (text, is_new.then(|| "New".into()))
    }));
    const NEXT: &str = "A newer one asks again.";
    match &mut lines[..] {
        [(only, None)] => *only = format!("{only}. {NEXT}"),
        _ => lines.push((NEXT.into(), None)),
    }
    Limit {
        name: if new.len() == 1 { "Image" } else { "Images" },
        lines,
    }
}

/// Everything in the second step but the fields.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Terms {
    pub question: &'static str,
    pub about: String,
    pub text: String,
    pub each: Vec<Limit>,
    pub all: String,
    pub reason: Reason,
    pub note: String,
    pub main: &'static str,
}

/// `new` is what the answer has too, apart from the totals in the fields.
pub(super) fn terms(request: &Request, container: &Container, new: &Normal, at: &Moment) -> Terms {
    let agent = brief(&request.agent);
    let project = brief(&container.project);
    let before = container.normal();
    let each = new.each;
    let limit = |name, value: String, now: u64, was: Option<u64>, words: fn(u64) -> String| {
        let was = was.filter(|was| *was != now);
        let was = was.map(|was| format!("Was {}", words(was)));
        Limit {
            name,
            lines: vec![(value, was)],
        }
    };
    let count = |n: u64| n.to_string();
    let was = before.map(|before| before.each);
    let up_to = |bytes| format!("Up to {}", exact_size(bytes));
    let first = before.is_none();
    Terms {
        question: match first {
            true => "Make this the normal?",
            false => "Make this the new normal?",
        },
        about: format!("For {agent} in {project}"),
        text: format!(
            "Containers up to this size are then normal for {agent} in {project}, until {project} reaches one of its totals."
        ),
        each: vec![
            limit(
                "CPUs",
                format!("Up to {}", each.cpus),
                each.cpus,
                was.map(|was| was.cpus),
                count,
            ),
            limit(
                "Memory",
                up_to(each.memory),
                each.memory,
                was.map(|was| was.memory),
                exact_size,
            ),
            limit(
                "Disk",
                format!("{}, and no access to your files", up_to(each.disk)),
                each.disk,
                was.map(|was| was.disk),
                exact_size,
            ),
            images(&new.images, before, at),
            Limit {
                name: "Network",
                lines: vec![("The one all containers share, with internet".into(), None)],
            },
        ],
        all: format!("All containers in {project} together"),
        reason: Reason::new(
            Tone::Plain,
            icons::NOTE,
            "Macus still asks you each time",
            "Later you can let normal containers run without a question. That isn’t available yet.",
        ),
        note: ends(request, at),
        main: match first {
            true => "Approve and make this the normal",
            false => "Approve and make this the new normal",
        },
    }
}

pub(super) fn field(field: Field) -> &'static str {
    match field {
        Field::Containers => "Containers",
        Field::Cpus => "CPUs",
        Field::Memory => "Memory",
        Field::Disk => "Disk",
    }
}

pub(super) fn unit(field: Field) -> &'static str {
    match field {
        Field::Containers | Field::Cpus => "",
        Field::Memory | Field::Disk => "GiB",
    }
}

fn amount(field: Field, value: u64) -> String {
    match field {
        Field::Containers | Field::Cpus => value.to_string(),
        Field::Memory | Field::Disk => size(value),
    }
}

/// Below a field: whether its number differs from the one before, and how.
pub(super) fn before(field: Field, now: Option<u64>, before: &Normal) -> (bool, String) {
    let before = before.totals.get(field);
    match now == Some(before) {
        true => (false, "As before".into()),
        false => (true, format!("Was {}", amount(field, before))),
    }
}

pub(super) fn problem(at: Field, why: Problem) -> String {
    let name = field(at);
    let with_unit = |number: u64| match unit(at) {
        "" => number.to_string(),
        unit => format!("{number} {unit}"),
    };
    match why {
        Problem::Empty => format!("{name}: enter a number."),
        Problem::NotWhole => format!("{name}: use a whole number."),
        Problem::Below(least) => format!(
            "{name}: at least {}. What is there now and this container count too.",
            with_unit(least)
        ),
        Problem::Above(most) => format!("{name}: at most {}.", with_unit(most)),
    }
}

/// What the totals mean, in containers of the largest size.
pub(super) fn room(proposal: &Proposal, totals: Totals) -> String {
    const WORDS: [&str; 11] = [
        "none", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    let room = proposal.room(totals);
    let count = usize::try_from(room).ok().and_then(|room| WORDS.get(room));
    let count = count.map_or(room.to_string(), |word| (*word).into());
    let unchanged = match totals == proposal.offered().totals {
        true => ", if you change nothing",
        false => "",
    };
    format!("Room for {count} of this size{unchanged}. Your own containers count too.")
}

// After an answer

const NORMAL_CHANGED: &str = "Your normal changed meanwhile";

/// About a request that can still be answered.
pub(super) fn news(news: News) -> Reason {
    let (title, text) = match news {
        News::Normal => (NORMAL_CHANGED, "Nothing was approved. Read it again."),
        News::Changed => (
            "This changed meanwhile",
            "Nothing was approved. Read it again.",
        ),
        News::NotNormal => (
            "This can’t become your normal",
            "Nothing was approved. You can still approve it once.",
        ),
        News::NotSent => (
            "Your answer didn’t arrive",
            "Nothing was approved. The request still waits for you.",
        ),
    };
    Reason::new(Tone::Warning, icons::WARNING, title, text)
}

/// A request that nobody can answer here any more.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Ending {
    pub question: String,
    pub about: String,
    pub reason: Reason,
}

pub(super) fn over(
    request: &Request,
    why: Over,
    given: Option<&(Answer, SystemTime)>,
    at: &Moment,
) -> Ending {
    let agent = brief(&request.agent);
    let (name, nothing) = match &request.wants {
        Wants::CreateContainer(container) => {
            let name = brief(&container.name);
            (name.clone(), format!("{name} wasn’t created"))
        }
        Wants::JoinProject { project, .. } => {
            let project = brief(project);
            let nothing = format!("{agent} didn’t join {project}");
            (format!("{agent} for {project}"), nothing)
        }
        Wants::OpenProject { claim }
        | Wants::NoMoreProjects { claim, .. }
        | Wants::ReopenProject { claim, .. } => {
            let name = brief(&claim.project);
            (name.clone(), format!("{name} wasn’t opened"))
        }
        Wants::Unreadable => ("the request".into(), "Nothing was approved".into()),
    };
    let asked = format!("{agent} asked {}.", at.past(request.asked));
    let warning = |icon, title: String, text: &str| Reason::new(Tone::Warning, icon, title, text);
    let end = match why {
        Over::Ended(end) => end,
        Over::Approved => End::Answered { approved: true },
        Over::Unknown { .. } => {
            let about = given.map_or(asked, |(answer, when)| {
                let when = at.past(*when);
                match answer {
                    Answer::Deny => format!("You denied {name} {when}."),
                    Answer::Approve if request.container().is_some() => {
                        format!("You approved {name} once {when}.")
                    }
                    Answer::Approve => format!("You approved {name} {when}."),
                    Answer::ApproveAsNormal(_) => {
                        format!("You approved {name} and a normal {when}.")
                    }
                }
            });
            return Ending {
                question: "Did your answer arrive?".into(),
                about,
                reason: warning(
                    icons::STALE,
                    "Macus didn’t confirm it".into(),
                    "Checking sends nothing again. It only asks what became of the request.",
                ),
            };
        }
    };
    let (question, reason) = match end {
        End::Time => (
            nothing,
            warning(
                icons::STALE,
                format!("The time ran out at {}", at.minute(request.ends)),
                &format!("{agent} can ask again."),
            ),
        ),
        End::NoAccess(when) => (
            nothing,
            warning(
                icons::FAILED,
                format!("{agent} has no access any more"),
                &format!(
                    "Its access ended {}, and this request with it.",
                    at.past(when)
                ),
            ),
        ),
        End::Answered { approved } => {
            let answer = if approved { "approved" } else { "denied" };
            // It can be the answer from here, if nobody knows what became of it.
            let place = match given {
                Some(_) => "",
                None => " in another place",
            };
            (
                // Approved does not say that it is there.
                if approved { question(request) } else { nothing },
                Reason::new(
                    Tone::Plain,
                    icons::NOTE,
                    format!("This was {answer}{place}"),
                    "That answer counts.",
                ),
            )
        }
    };
    Ending {
        question,
        about: asked,
        reason,
    }
}

/// A request that waits, although the app cannot read what the agent asks.
pub(super) fn unreadable(request: &Request, at: &Moment) -> Ending {
    let agent = brief(&request.agent);
    Ending {
        question: question(request),
        about: format!("{agent} asked {}.", at.past(request.asked)),
        reason: Reason::new(
            Tone::Warning,
            icons::WARNING,
            "Macus sent something that this app can’t read",
            format!(
                "Nothing was approved. It ends by itself at {}.",
                at.future(request.ends)
            ),
        ),
    }
}

/// How far a project is that the owner has approved.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Course {
    pub title: String,
    pub about: String,
    pub steps: Vec<Line>,
    pub note: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LineState {
    Done,
    Going,
    Failed,
    Next,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Line {
    pub state: LineState,
    pub title: String,
    pub text: Option<&'static str>,
    pub time: String,
}

pub(super) fn course(opening: &Opening, at: &Moment) -> Course {
    let agent = brief(&opening.agent);
    let project = brief(&opening.project);
    let current = opening.step();
    let mut steps = vec![Line {
        state: LineState::Done,
        title: "You approved it".into(),
        text: None,
        time: at.second(opening.approved),
    }];
    for step in [Step::Making, Step::Access, Step::Ready] {
        let done = opening.done(step);
        let (state, time) = match (done, opening.stopped) {
            (Some(when), _) => (LineState::Done, at.second(when)),
            (None, Some(when)) if step == current => (LineState::Failed, at.second(when)),
            (None, None) if step == current => (LineState::Going, "now".into()),
            _ => (LineState::Next, String::new()),
        };
        let (title, text) = match (step, state) {
            (Step::Making, LineState::Done) => ("Project made in Incus".into(), None),
            (Step::Making, LineState::Failed) => (
                "The project isn’t made yet".into(),
                Some("Incus didn’t answer. Your approval is kept."),
            ),
            (Step::Making, _) => ("Making the project in Incus".into(), None),
            (Step::Access, LineState::Done) => (format!("{agent} has access"), None),
            (Step::Access, LineState::Failed) => (
                format!("{agent} has no access yet"),
                Some("ExOS didn’t answer. Your approval is kept."),
            ),
            (Step::Access, _) => (format!("Giving {agent} access"), None),
            (Step::Ready, _) => ("Ready".into(), None),
        };
        // The last step takes no time of its own.
        let time = if step == Step::Ready {
            String::new()
        } else {
            time
        };
        steps.push(Line {
            state,
            title,
            text,
            time,
        });
    }
    let (title, about, note) = match (current, opening.stopped) {
        (Step::Ready, _) => (
            format!("{project} is open"),
            format!("{agent} can work there now"),
            "",
        ),
        (_, Some(_)) => (
            format!("{project} isn’t open yet"),
            format!("For {agent}"),
            "",
        ),
        (_, None) => (
            format!("Opening {project}"),
            format!("For {agent}. This takes a few seconds."),
            "Goes on if you close this window.",
        ),
    };
    Course {
        title,
        about,
        steps,
        note,
    }
}

/// Every character that nobody can see stands as its code, so that a text
/// hides nothing and does not change its line.
pub(super) fn exact(text: &str) -> String {
    text.chars().map(seen).collect()
}

fn seen(c: char) -> String {
    match visible(c.encode_utf8(&mut [0; 4])).is_empty() {
        true => c.escape_unicode().to_string(),
        false => c.into(),
    }
}

/// Whether the card shows this text to its end.
pub(super) fn shows_all(text: &str) -> bool {
    !text.trim().is_empty() && brief(text) == exact(text)
}

/// A text from an agent or from Macus, with a limit in length that counts the
/// codes too. The exact request has all of it.
pub(super) fn brief(text: &str) -> String {
    const MOST: usize = 200;
    let (mut shown, mut length) = (String::new(), 0);
    for part in text.chars().map(seen) {
        length += part.chars().count();
        if length > MOST {
            return format!("{}…", shown.trim_end());
        }
        shown += &part;
    }
    shown
}
