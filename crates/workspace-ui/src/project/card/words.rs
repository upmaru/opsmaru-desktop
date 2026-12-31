//! What a card says, as data. A word from Macus is only shown.
use super::{News, Over, Problem, Project, Question};
use crate::{access::agent_name, icons, project::agents::words::size, request::Source};
use gpui_kit::assets::IconName;
use observation::{
    pairing::{Access, Agent},
    visible,
};

pub(super) const CANCEL: &str = "Cancel";
pub(super) const CLOSE: &str = "Close";
pub(super) const CHECK: &str = "Check again";
pub(super) const CONNECT: &str = "Connect an agent";
pub(super) const SHOW: &str = "Show project";
pub(super) const REPOSITORY: &str = "Repository";
pub(super) const AGENT: &str = "Agent";
pub(super) const SENDING: &str = "Sending this to Macus.";
pub(super) const CHECKING: &str = "Checking what became of it.";
/// It never has what was in the field.
pub(super) const LINK: &str = "Only an address such as acme/shop works. The app removed the link, because one can have a password in it.";
const PARTS: &str = "Write the owner and the name, such as acme/shop.";
const CHARACTERS: &str = "An address has only letters, digits, hyphens, dots and underscores.";
pub(super) const REFUSED: &str = "Macus can’t use this address. Check it and try again.";
pub(super) const SAME: &str = "This is its repository now.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Picture {
    /// An empty place.
    Place,
    /// A container in which an agent works.
    Container,
}

/// A yellow box, or a line with an icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Point {
    pub icon: IconName,
    pub title: String,
    pub text: String,
}

impl Point {
    fn new(icon: IconName, title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            icon,
            title: title.into(),
            text: text.into(),
        }
    }

    /// For assistive technology.
    pub(super) fn said(&self) -> String {
        let end = |text: &str| match text.is_empty() || text.ends_with('.') {
            true => text.to_owned(),
            false => format!("{text}."),
        };
        format!("{} {}", end(&self.title), end(&self.text))
    }
}

/// The card while the owner can still say yes.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Face {
    pub picture: Picture,
    pub title: String,
    pub about: String,
    pub warning: Option<Point>,
    pub points: Vec<Point>,
    pub main: String,
}

/// The end of a name that is too long is cut. Incus and Macus allow no name
/// that is longer.
pub(super) fn brief(text: &str) -> String {
    const MOST: usize = 255;
    let text = visible(text);
    match text.char_indices().nth(MOST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// Such as Claude Code, in the middle of a sentence.
fn called(agent: Agent) -> &'static str {
    match agent {
        Agent::Other => "the other MCP client",
        agent => agent_name(agent),
    }
}

fn first_upper(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + chars.as_str()
}

/// Such as web-build and postgres. Three of them at most, and how many more.
fn list(names: &[String]) -> String {
    const SHOWN: usize = 3;
    let mut shown: Vec<_> = names.iter().take(SHOWN).map(|name| brief(name)).collect();
    let last = match names.len() - shown.len() {
        0 => shown.pop().unwrap_or_default(),
        more => format!("{more} more"),
    };
    match shown.is_empty() {
        true => last,
        false => format!("{} and {last}", shown.join(", ")),
    }
}

/// The agents that have the project, at the start of a sentence.
fn members(project: &Project) -> Option<String> {
    let names = project.agents.iter().map(|member| called(member.agent));
    let names: Vec<_> = names.map(str::to_owned).collect();
    (!names.is_empty()).then(|| first_upper(&list(&names)))
}

fn place(source: &Source) -> String {
    match source {
        Source::Repository(address) => brief(address),
        Source::Folder(name) => format!("the folder {}", brief(name)),
    }
}

/// What an agent can do in the project.
pub(super) fn can(access: Access) -> &'static str {
    match access {
        Access::Changes => "Can ask for containers there",
        Access::LookOnly => "Can only look there",
    }
}

pub(super) fn face(question: &Question, chosen: Option<Agent>) -> Face {
    let picture = match question.project() {
        Some(project)
            if project
                .containers
                .as_ref()
                .is_none_or(|all| !all.is_empty()) =>
        {
            Picture::Container
        }
        _ => Picture::Place,
    };
    let name = question.project().map(|project| brief(&project.name));
    let name = name.unwrap_or_default();
    let (title, about, warning, points, main) = match question {
        Question::Open => {
            let asks = Point::new(
                icons::ASK,
                "You still approve each container",
                "Macus asks you every time",
            );
            let warning = chosen.is_none().then(|| {
                Point::new(
                    icons::WARNING,
                    "No agent has access to Macus",
                    "A project is for an agent. Connect one first, and then open the project.",
                )
            });
            let points = match chosen {
                Some(_) => vec![asks],
                None => Vec::new(),
            };
            let about = "It starts empty.".to_owned();
            (
                "Open a project".to_owned(),
                about,
                warning,
                points,
                "Open it".to_owned(),
            )
        }
        Question::AddAgent(project) => {
            let about = match &project.source {
                Some(source) => format!("For {}", place(source)),
                None => String::new(),
            };
            let warning = match chosen {
                Some(_) => Point::new(
                    icons::SEES,
                    format!("The agent could then see everything in {name}"),
                    what_is_there(project),
                ),
                None => Point::new(
                    icons::WARNING,
                    "No other agent has access to Macus",
                    format!("Connect one first, and then add it to {name}."),
                ),
            };
            let main = match chosen {
                Some(Agent::Other) => "Add other client".into(),
                agent => format!("Add {}", agent.map_or("agent", agent_name)),
            };
            (
                format!("Add an agent to {name}"),
                about,
                Some(warning),
                Vec::new(),
                main,
            )
        }
        Question::RemoveAgent(project, agent) => {
            let title = format!("Remove {} from {name}?", called(*agent));
            let about = "You can add it again later.".into();
            (
                title,
                about,
                None,
                removing(project, *agent, &name),
                "Remove".into(),
            )
        }
        Question::Repository(project) => {
            let about = match &project.source {
                Some(Source::Folder(_)) => "It has a folder and no repository now".into(),
                _ => "For a repository that was renamed or moved".to_owned(),
            };
            let stays = Point::new(
                icons::PROJECT,
                format!("The project is still called {name}"),
                "Its containers and agents stay",
            );
            let title = format!("Change the repository of {name}");
            (title, about, None, vec![stays], "Change it".into())
        }
        Question::Close(project) => {
            let title = format!("Close {name}?");
            let about = "You can open it again later.".into();
            (
                title,
                about,
                None,
                closing(project, &name),
                "Close project".into(),
            )
        }
    };
    Face {
        picture,
        title,
        about,
        warning,
        points,
        main,
    }
}

/// What the new agent could see, and who sees it now.
fn what_is_there(project: &Project) -> String {
    let containers = project.containers.as_ref().map(|all| match all.len() {
        0 => "It has no containers yet.".to_owned(),
        1 => format!("It has 1 container: {}.", list(all)),
        count => format!("It has {count} containers: {}.", list(all)),
    });
    let agents = match (members(project), project.agents.len()) {
        (None, _) => "No agent uses it now.".into(),
        (Some(names), 1) => format!("{names} uses it now."),
        (Some(names), _) => format!("{names} use it now."),
    };
    match containers {
        Some(containers) => format!("{containers} {agents}"),
        None => agents,
    }
}

fn removing(project: &Project, agent: Agent, name: &str) -> Vec<Point> {
    let who = first_upper(called(agent));
    let mut points = vec![Point::new(
        icons::HIDDEN,
        format!("{who} can’t see or use {name} any more"),
        "It keeps its other projects",
    )];
    let there = project.containers.as_ref().map(Vec::len);
    points.extend(
        match there {
            Some(0) => None,
            Some(1) => Some((
                "The container there stays".into(),
                "You can still use and delete it",
            )),
            Some(count) => {
                let title = format!("The {count} containers there stay");
                Some((title, "You can still use and delete them"))
            }
            None => Some((
                "Its containers stay".into(),
                "You can still use and delete them",
            )),
        }
        .map(|(title, text)| Point::new(icons::INSTANCE, title, text)),
    );
    let member = project.agents.iter().find(|member| member.agent == agent);
    points.extend(
        member
            .and_then(|member| match member.waiting {
                0 => None,
                1 => Some("Its request for a container ends".to_owned()),
                count => Some(format!("Its {count} requests for containers end")),
            })
            .map(ends),
    );
    if member.is_some_and(|member| member.has_normal) {
        points.push(Point::new(
            icons::NORMAL,
            format!("Its normal in {name} is gone"),
            "If you add it again, Macus asks about its first container",
        ));
    }
    points
}

fn ends(title: String) -> Point {
    Point::new(icons::ASK, title, "Nothing is created")
}

fn closing(project: &Project, name: &str) -> Vec<Point> {
    let there = project.containers.as_ref().map(Vec::len);
    let mut points = Vec::new();
    if there != Some(0) {
        let title = match there {
            Some(1) => "Its container stays".into(),
            Some(count) => format!("Its {count} containers stay"),
            None => "Its containers stay".into(),
        };
        let they = if there == Some(1) { "It" } else { "They" };
        let text = match (project.memory, project.disk) {
            (Some(memory), Some(disk)) => {
                let (memory, disk) = (size(memory), size(disk));
                format!("{they} can go on using up to {memory} of memory and {disk} of disk")
            }
            // One has no limit, or it is not known. No number is true then.
            _ => format!("{they} can go on using memory and disk"),
        };
        points.push(Point::new(icons::INSTANCE, title, text));
    }
    let who = members(project).unwrap_or_else(|| "Agents".into());
    points.push(match there {
        Some(0) => Point::new(
            icons::HIDDEN,
            format!("{who} can’t use it any more"),
            "Other projects stay as they are",
        ),
        Some(1) => Point::new(
            icons::HIDDEN,
            format!("{who} can’t see or use it any more"),
            "Agents can’t delete it either. Only you can.",
        ),
        _ => Point::new(
            icons::HIDDEN,
            format!("{who} can’t see or use them any more"),
            "Agents can’t delete them either. Only you can.",
        ),
    });
    let waiting = project.agents.iter().map(|member| member.waiting);
    points.extend(match waiting.fold(0, u64::saturating_add) {
        0 => None,
        1 => Some(ends("The request for a container ends".into())),
        count => Some(ends(format!("The {count} requests for containers end"))),
    });
    let at = match &project.source {
        Some(source) => place(source),
        None => "its repository".into(),
    };
    let still = match there {
        Some(0) => "If you open it again, it has the same name",
        Some(1) => "If you open it again, this container is still in it",
        _ => "If you open it again, these containers are still in it",
    };
    let title = format!("The name {name} stays with {at}");
    points.push(Point::new(icons::PROJECT, title, still));
    points
}

/// Below the field, while nothing is wrong.
pub(super) fn hint(question: &Question) -> String {
    match question.project() {
        Some(project) => {
            let name = brief(&project.name);
            format!("An agent that asks for this repository then gets {name}.")
        }
        None => "Macus names the project after the repository. The name stays.".into(),
    }
}

pub(super) fn problem(problem: Problem) -> &'static str {
    match problem {
        Problem::Link => LINK,
        Problem::Characters => CHARACTERS,
        Problem::Parts | Problem::Empty => PARTS,
    }
}

pub(super) fn exists(name: &str) -> String {
    format!("This repository already has the project {}.", brief(name))
}

/// Why the owner has to look again.
pub(super) fn news(news: News) -> Point {
    let (title, text) = match news {
        News::Changed => (
            "This changed meanwhile".to_owned(),
            "Nothing was changed from here. Read it again.",
        ),
        News::NotSent => (
            "This didn’t reach Macus".into(),
            "Nothing was changed. You can try again.",
        ),
        News::NoAccess(agent) => (
            format!("{} has no access any more", first_upper(called(agent))),
            "Nothing was changed.",
        ),
    };
    Point::new(icons::WARNING, title, text)
}

/// A card on which nobody can say yes any more.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Ending {
    pub title: String,
    pub about: String,
    pub reason: Point,
}

pub(super) fn over(question: &Question, asked: Option<Agent>, over: Over) -> Ending {
    let name = question.project().map(|project| brief(&project.name));
    let name = name.unwrap_or_default();
    let (title, about, reason) = match over {
        Over::Unknown { .. } => {
            let agent = asked.map_or("the agent", called);
            let (title, about) = match question {
                Question::Open => (
                    "Did the project open?".to_owned(),
                    "You asked Macus to open it.".to_owned(),
                ),
                Question::AddAgent(_) => (
                    format!("Did {agent} get {name}?"),
                    "You asked Macus to add it.".into(),
                ),
                Question::RemoveAgent(_, agent) => (
                    format!("Does {} still have {name}?", called(*agent)),
                    "You asked Macus to remove it.".into(),
                ),
                Question::Repository(_) => (
                    format!("Did the repository of {name} change?"),
                    "You asked Macus to change it.".into(),
                ),
                Question::Close(_) => (
                    format!("Did {name} close?"),
                    "You asked Macus to close it.".into(),
                ),
            };
            let reason = Point::new(
                icons::STALE,
                "Macus didn’t confirm it",
                "Checking sends nothing again. It only asks what became of it.",
            );
            (title, about, reason)
        }
        Over::Replaced => (
            format!("{name} is another project now"),
            "It only has the same name.".into(),
            Point::new(
                icons::WARNING,
                "The project that you saw is gone",
                format!(
                    "Nothing was sent for the new one. Look at {name} again before you change it."
                ),
            ),
        ),
        Over::Gone => (
            format!("{name} isn’t there any more"),
            "It was there when this card opened.".into(),
            Point::new(
                icons::WARNING,
                "Macus has no such project now",
                "This card can’t change it.",
            ),
        ),
        Over::Left(agent) => (
            format!("{} isn’t in {name} any more", first_upper(called(agent))),
            "It was when this card opened.".into(),
            Point::new(
                icons::NOTE,
                "There is nothing to remove",
                "Nothing was changed from here.",
            ),
        ),
    };
    Ending {
        title,
        about,
        reason,
    }
}
