//! The Agents map: who may use this computer's instances, and which coding
//! agents were found inside them. It says only what the app has been told.
//! Nothing reports what an agent does, asks for or last used, so no line and
//! no word here suggests it.
use super::graph::{Badge, Graph, Item, ItemId, Line, Link, Note, Place, Tone};
use crate::{
    access, icons,
    instances::sort_projects,
    sidebar::this_mac,
    status::{Meaning, State},
};
use gpui_kit::assets::IconName;
use jiff::tz::TimeZone;
use observation::{
    Agent, Connection, INSTANCE_LIMIT, Instance, InstanceKey, InstanceState, Instances, Masked,
    Observation, Opened, ProcessKey, Reading, ReadingState,
    pairing::{self, Access, Standing},
    visible,
};
use std::{collections::HashMap, sync::Arc};

/// What the app knows. Every part is what a page already has.
#[derive(Clone, Debug)]
pub struct Facts {
    pub observation: Observation,
    /// The agents that can be connected, as the product last reported them.
    /// Empty if nobody asked. Those without access are left out.
    pub agents: Vec<(pairing::Agent, Standing)>,
    pub instances: Option<Instances>,
    /// The page can open Settings, where the facts about this computer are.
    pub settings: bool,
    /// The agents inside instances that were looked into. Without any, the map
    /// ends at the instances. The product reads only the open instance, so
    /// the map cannot say anything about the others.
    pub found: Vec<Found>,
}

/// The coding agents in one instance.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub instance: InstanceKey,
    /// False if this is from a reading that is not current.
    pub current: bool,
    pub agents: Vec<FoundAgent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FoundAgent {
    pub process: ProcessKey,
    pub agent: Agent,
    pub folder: Option<Masked>,
}

impl Found {
    /// None without a reading.
    pub fn of(opened: &Opened) -> Option<Self> {
        let reading: &Reading = opened.reading.as_deref()?;
        let agents = reading.agents().iter().map(|row| FoundAgent {
            process: reading.rows()[row.row].process.key(),
            agent: row.agent,
            folder: row.folder.clone(),
        });
        Some(Self {
            instance: opened.key.clone(),
            current: opened.state == ReadingState::Live,
            agents: agents.collect(),
        })
    }
}

const OPEN: Option<&str> = Some("Open instance");
const OPEN_PROJECT: Option<&str> = Some("Open project");
/// A project shows this many instances, then how many more there are.
const SHOWN: usize = 100;
const CANNOT_TELL: &str = "The app cannot tell whether it is working or waiting.";

impl Facts {
    fn connection(&self) -> Connection {
        self.observation.connection()
    }

    /// Both make the same map. It compares lists by their rows without reading
    /// them, so that a long one costs little.
    pub(super) fn same(&self, other: &Self) -> bool {
        let list = |facts: &Self| {
            let list = facts.instances.as_ref();
            list.map(|list| (list.state, list.more, list.making.clone()))
        };
        let rows = |facts: &Self| facts.instances.as_ref().map(|list| list.rows.clone());
        let same_rows = match (rows(self), rows(other)) {
            (Some(one), Some(other)) => Arc::ptr_eq(&one, &other),
            (one, other) => one.is_none() && other.is_none(),
        };
        same_rows
            && list(self) == list(other)
            && self.connection() == other.connection()
            && State::of(&self.observation) == State::of(&other.observation)
            && self.agents == other.agents
            && self.settings == other.settings
            && self.found == other.found
    }

    #[cfg(test)]
    pub(super) fn graph(&self) -> Graph {
        self.graph_for(&access::Route::Direct)
    }

    pub(super) fn graph_for(&self, route: &access::Route) -> Graph {
        let mut graph = Graph::default();
        let known = self
            .instances
            .clone()
            .and_then(|data| access::known(self.connection(), data));
        graph.note = self.note(known.as_ref());
        let shown = known.filter(|data| {
            matches!(
                data.state,
                InstanceState::Current | InstanceState::NotCurrent(_)
            )
        });
        let rows: &[_] = shown.as_ref().map_or(&[], |data| &data.rows);
        let current = matches!(&shown, Some(data) if data.state == InstanceState::Current);

        let mut projects: Vec<(&str, Vec<&Instance>)> = vec![];
        let mut index = HashMap::new();
        for row in rows {
            let at = *index.entry(row.project.as_str()).or_insert_with(|| {
                projects.push((&row.project, vec![]));
                projects.len() - 1
            });
            projects[at].1.push(row);
        }
        // As in the sidebar.
        let mut names: Vec<_> = projects
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        sort_projects(&mut names);
        let order: HashMap<_, _> = names.iter().zip(0..).collect();
        projects.sort_by_key(|(name, _)| order[&(*name).to_owned()]);

        let host = self.host(shown.as_ref().map(|_| (rows.len(), projects.len())));
        let host_name = host.name.clone();
        for (agent, standing) in &self.agents {
            if let Some((item, link)) =
                self.agent(*agent, *standing, &host_name, route.words(*agent))
            {
                graph.items.push(item);
                graph.links.push(link);
            }
        }
        graph.items.push(host);
        let found: HashMap<_, _> = self.found.iter().map(|f| (&f.instance, f)).collect();
        let (mut members, mut inside) = (vec![], vec![]);
        for (project, instances) in projects {
            let (item, link) = group(project, &instances, current, &host_name);
            let name = item.name.clone();
            graph.items.push(item);
            graph.links.push(link);
            for instance in instances.iter().take(SHOWN) {
                let making = shown.as_ref().is_some_and(|data| data.is_making(instance));
                let looked = found.get(&instance.key()).copied();
                let (item, link) = member(instance, &name, making, current, looked);
                for agent in looked.iter().flat_map(|found| &found.agents) {
                    let live = current && looked.is_some_and(|found| found.current);
                    inside.push(coding_agent(agent, instance, &item.name, live));
                }
                members.push((item, link));
            }
            if let Some(rest) = instances.len().checked_sub(SHOWN).filter(|n| *n > 0) {
                members.push(more(project, &name, rest, current));
            }
        }
        for (item, link) in members.into_iter().chain(inside) {
            graph.items.push(item);
            graph.links.push(link);
        }
        graph
    }

    /// `counts` are the instances and projects on the map, if there is a list.
    fn host(&self, counts: Option<(usize, usize)>) -> Item {
        let state = State::of(&self.observation);
        let (meaning, word) = (state.meaning(), state.word());
        let wrong = matches!(meaning, Meaning::Stale | Meaning::Failed);
        let live = self.connection() == Connection::Live;
        let mut detail = match live {
            true => String::new(),
            false => crate::diagnostic(self.connection()).1.to_owned(),
        };
        if let Some((instances, projects)) = counts {
            let has = if live { "Has" } else { "Had" };
            let of = count(instances, "instance");
            let sentence = match instances {
                0 => format!("{has} no instances."),
                _ => format!("{has} {of} in {}.", count(projects, "project")),
            };
            detail = format!("{detail} {sentence}").trim().to_owned();
        }
        if detail.is_empty() {
            detail = "The service on this computer answers.".into();
        }
        let tone = Tone::from(meaning);
        Item {
            id: ItemId::Host,
            place: Place::Host,
            kind: "computer",
            of: String::new(),
            icon: if wrong {
                meaning.icon()
            } else {
                icons::THIS_MAC
            },
            tone: if wrong { tone } else { Tone::Quiet },
            dashed: wrong,
            old: false,
            name: this_mac().into(),
            line: word.into(),
            badge: badge(tone, meaning.icon(), word),
            detail,
            action: self.settings.then_some("Open settings"),
        }
    }

    fn agent(
        &self,
        agent: pairing::Agent,
        standing: Standing,
        host: &str,
        words: access::Words,
    ) -> Option<(Item, Link)> {
        let name = access::agent_name(agent);
        let line = match standing {
            Standing::NoAccess | Standing::Ended => return None,
            // The link goes to the host. A token that can ask for its first
            // project works, without giving access to any instance.
            Standing::HasAccess { access, .. }
                if self.connection() == Connection::Live
                    && words.projects.is_some_and(|p| {
                        !matches!(p, access::Projects::Known(rows) if rows.is_empty() && access == Access::Changes)
                            && p.confirmed().next().is_none()
                    }) =>
            {
                Line::NotWorking
            }
            Standing::HasAccess { .. } => match self.connection() {
                Connection::Live => Line::Allowed,
                _ => Line::LastKnown,
            },
            Standing::Elsewhere(_) => Line::NotWorking,
        };
        // An earlier token may allow what the current one does not.
        let more = matches!(
            standing,
            Standing::HasAccess {
                access: Access::LookOnly,
                earlier: Some(Access::Changes),
                ..
            }
        );
        // A wider earlier token says nothing about its project access.
        // Keep the project status in the label and the warning in the detail.
        let word = if more && words.projects.is_none() {
            "Earlier token works"
        } else {
            words.standing(standing)
        };
        let mut detail = match standing {
            Standing::HasAccess {
                access, expires, ..
            } => {
                let may = match (words.projects, access) {
                    (Some(_), _) => words.panel(standing).unwrap_or_default(),
                    (None, Access::LookOnly) if more => {
                        "Its current token can look at every instance and change nothing.".into()
                    }
                    (None, Access::LookOnly) => {
                        "It can look at every instance and change nothing.".into()
                    }
                    (None, Access::Changes) => {
                        "It can create, change and stop every instance and run commands in them."
                            .into()
                    }
                };
                match access::day(expires, TimeZone::system()) {
                    Some(day) if words.projects.is_some() => {
                        format!("{may} The current token ends {day}.")
                    }
                    Some(day) if more => format!("{may} That token ends {day}."),
                    Some(day) => format!("{may} Access ends {day}."),
                    None => may,
                }
            }
            _ => "It cannot connect with the token it has.".into(),
        };
        if (words.projects.is_none() || matches!(standing, Standing::Elsewhere(_)))
            && let Some(earlier) = words.earlier(standing)
        {
            detail.push_str(&format!(" {earlier}"));
        }
        let works = line != Line::NotWorking;
        let old = line == Line::LastKnown;
        let (tone, icon) = match line {
            Line::Allowed if more => (Tone::Warn, icons::STALE),
            Line::Allowed => (Tone::Good, icons::DONE),
            Line::NotWorking => (Tone::Bad, icons::FAILED),
            _ => (Tone::Warn, icons::STALE),
        };
        let spoken = match line {
            Line::LastKnown if words.projects.is_some() => {
                format!("Last known for {name} on {host}. {word}. {detail}")
            }
            _ if words.projects.is_some() => format!("{name} on {host}. {word}. {detail}"),
            Line::Allowed => format!("{name} has access to the instances on {host}."),
            Line::NotWorking => format!("{name} cannot connect to {host}."),
            _ => format!("{name} was last known to have access to {host}."),
        };
        let id = ItemId::Agent(agent);
        let item = Item {
            id: id.clone(),
            place: Place::Source,
            kind: if words.projects.is_some() {
                "agent"
            } else {
                "agent with access"
            },
            of: format!("on {host}"),
            icon: if works && !old && !more {
                icons::AGENT
            } else {
                icon
            },
            tone: if works && !more { Tone::Quiet } else { tone },
            dashed: !works,
            old,
            name: name.into(),
            line: if old && words.projects.is_none() {
                "Last known access".into()
            } else {
                aged(word, !old)
            },
            badge: badge(tone, icon, word),
            detail,
            action: Some("Manage access"),
        };
        let link = Link {
            from: id,
            to: ItemId::Host,
            line,
            spoken,
        };
        Some((item, link))
    }

    /// Why the instances are not there, or not current.
    fn note(&self, known: Option<&Instances>) -> Option<Note> {
        use InstanceState::*;
        let note = |tone, icon, text: &str| {
            Some(Note {
                tone,
                icon,
                text: text.into(),
            })
        };
        let Some(data) = known else {
            // The computer itself says what is wrong.
            return match self.connection() {
                Connection::Live => note(Tone::Quiet, icons::NOTE, "No list of instances"),
                _ => None,
            };
        };
        match data.state {
            NotConnected | Removed => note(
                Tone::Quiet,
                icons::NOTE,
                "Connect to workloads to see instances. The button is on Now",
            ),
            Failed(_) => note(
                Tone::Bad,
                icons::FAILED,
                "This app could not get access to instances",
            ),
            Connecting | Waiting => note(
                Tone::Live,
                icons::PROGRESS,
                "Waiting for the list of instances",
            ),
            Current if data.rows.is_empty() => note(Tone::Quiet, icons::NOTE, "No instances yet"),
            Current if data.more => note(
                Tone::Quiet,
                icons::NOTE,
                &format!("Only the first {INSTANCE_LIMIT} instances are here"),
            ),
            Current => None,
            NotCurrent(why) => note(
                Tone::Warn,
                icons::STALE,
                &format!("Last known. {}", first_sentence(access::reason(why))),
            ),
        }
    }
}

fn badge(tone: Tone, icon: IconName, text: impl Into<String>) -> Badge {
    Badge {
        tone,
        icon,
        text: text.into(),
    }
}

/// What a line has room for in the smallest window, without its full stop.
fn first_sentence(text: &str) -> &str {
    text.split(". ")
        .next()
        .unwrap_or(text)
        .trim_end_matches('.')
}

/// Text that someone else wrote.
fn shown(text: &str) -> String {
    match visible(text) {
        text if text.trim().is_empty() => "Unnamed".into(),
        text => text,
    }
}

fn count(n: usize, what: &str) -> String {
    match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

fn group(name: &str, instances: &[&Instance], current: bool, host: &str) -> (Item, Link) {
    let id = ItemId::Project(name.to_owned());
    let name = shown(name);
    let total = count(instances.len(), "instance");
    let running = |i: &&&Instance| matches!(i.status.as_str(), "Running" | "Ready");
    let running = instances.iter().filter(running).count();
    let detail = match (running, current) {
        (0, true) => format!("Has {total}. None is running."),
        (n, true) => format!("Has {total}, {n} running."),
        (0, false) => format!("Had {total}. None was running."),
        (n, false) => format!("Had {total}, {n} running."),
    };
    let badge = match current {
        true => badge(Tone::Quiet, icons::PROJECT, "Project"),
        false => badge(Tone::Warn, icons::STALE, "Last known"),
    };
    let link = Link {
        from: ItemId::Host,
        to: id.clone(),
        line: known(current),
        spoken: format!("{host} contains the project {name}."),
    };
    let item = Item {
        id,
        place: Place::Group,
        kind: "project",
        of: format!("on {host}"),
        icon: icon(icons::PROJECT, current),
        tone: Tone::Quiet,
        dashed: false,
        old: !current,
        name,
        line: match current {
            true => total,
            false => aged(&instances.len().to_string(), false),
        },
        badge,
        detail,
        action: OPEN_PROJECT,
    };
    (item, link)
}

/// The instances that have no card.
fn more(project: &str, name: &str, rest: usize, current: bool) -> (Item, Link) {
    let id = ItemId::More(project.to_owned());
    let link = Link {
        from: ItemId::Project(project.to_owned()),
        to: id.clone(),
        line: known(current),
        spoken: format!("{name} contains {rest} more."),
    };
    let item = Item {
        id,
        place: Place::Member(link.from.clone()),
        kind: "instances",
        of: format!("in {name}"),
        icon: icon(icons::INSTANCE, current),
        tone: Tone::Quiet,
        dashed: false,
        old: !current,
        name: format!("{rest} more"),
        line: format!("In {name}"),
        badge: badge(Tone::Quiet, icons::INSTANCE, "Not shown"),
        detail: format!("The map shows the first {SHOWN} instances of {name}."),
        action: OPEN_PROJECT,
    };
    (item, link)
}

fn icon(icon: IconName, current: bool) -> IconName {
    match current {
        true => icon,
        false => icons::STALE,
    }
}

fn aged(line: &str, current: bool) -> String {
    match current {
        true => line.to_owned(),
        false => format!("Last known: {line}"),
    }
}

fn known(current: bool) -> Line {
    if current {
        Line::Contains
    } else {
        Line::LastKnown
    }
}

fn member(
    instance: &Instance,
    project: &str,
    making: bool,
    current: bool,
    found: Option<&Found>,
) -> (Item, Link) {
    let id = ItemId::Instance(instance.key());
    let name = shown(&instance.name);
    let failed = instance.status == "Error";
    let status = match visible(&instance.status) {
        _ if making => "Creating".into(),
        text if text.trim().is_empty() => "Status not known".into(),
        text => text,
    };
    let meaning = match status.as_str() {
        _ if making => Meaning::Progress,
        _ if failed => Meaning::Failed,
        _ if !current => Meaning::Stale,
        "Running" | "Ready" => Meaning::Healthy,
        "Starting" | "Stopping" | "Aborting" | "Freezing" | "Thawed" => Meaning::Progress,
        _ => Meaning::Neutral,
    };
    let (tone, state) = (Tone::from(meaning), meaning.icon());
    let line = aged(&status, current);
    let kind = match instance.kind.as_str() {
        "container" => "Container".to_owned(),
        "virtual-machine" => "Virtual machine".to_owned(),
        other => shown(other),
    };
    let mut detail = format!("{kind} in {project}");
    if let Some(image) = instance.image.as_deref().map(visible)
        && !image.trim().is_empty()
    {
        detail.push_str(&format!(", from {image}"));
    }
    detail.push('.');
    match found {
        Some(found) => {
            let agents = match found.agents.len() {
                0 => "no known agents".into(),
                n => count(n, "agent"),
            };
            let was = if current && found.current {
                "has"
            } else {
                "had"
            };
            detail.push_str(&format!(" It {was} {agents} inside."));
        }
        None if current && status == "Running" => {
            detail.push_str(" Open it to look for agents inside.");
        }
        None => {}
    }
    let link = Link {
        from: ItemId::Project(instance.project.clone()),
        to: id.clone(),
        line: if making { Line::Making } else { known(current) },
        spoken: format!("{project} contains {name}."),
    };
    let item = Item {
        id,
        place: Place::Member(link.from.clone()),
        kind: "instance",
        of: format!("in {project}"),
        icon: match failed || making {
            true => state,
            false => icon(icons::INSTANCE, current),
        },
        tone: if failed || making { tone } else { Tone::Quiet },
        dashed: failed,
        old: !current,
        name,
        badge: badge(tone, state, line.clone()),
        line,
        detail,
        action: OPEN,
    };
    (item, link)
}

fn coding_agent(
    found: &FoundAgent,
    instance: &Instance,
    inside: &str,
    current: bool,
) -> (Item, Link) {
    let key = instance.key();
    let id = ItemId::Found(key.clone(), found.process);
    let name = found.agent.name();
    // The spoken form has words in place of what is masked.
    let folder = found.folder.as_ref().map(Masked::spoken);
    let folder = folder.filter(|folder| !folder.trim().is_empty());
    // The end of a folder names the project.
    let last = folder.map(|folder| {
        let text = folder.trim_end_matches('/');
        text.rsplit('/').next().unwrap_or(text).to_owned()
    });
    let line = match last {
        Some(last) if !last.is_empty() => format!("In {last}"),
        _ => "Folder not known".into(),
    };
    let place = match folder {
        Some(folder) => format!("In {inside}, in {folder}."),
        None => format!("In {inside}."),
    };
    let badge = match current {
        true => badge(Tone::Quiet, icons::AGENT, "Found"),
        false => badge(Tone::Warn, icons::STALE, "Last known"),
    };
    let item = Item {
        id: id.clone(),
        place: Place::Inside(ItemId::Instance(key.clone())),
        kind: "agent",
        of: format!("in {inside}"),
        icon: icon(icons::AGENT, current),
        tone: Tone::Quiet,
        dashed: false,
        old: !current,
        name: name.into(),
        line,
        badge,
        detail: format!("{place} Found by program name. {CANNOT_TELL}"),
        action: OPEN,
    };
    let link = Link {
        from: ItemId::Instance(key),
        to: id,
        line: known(current),
        spoken: format!("{inside} contains {name}."),
    };
    (item, link)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{ProjectAccess, Projects, Words};
    use crate::sidebar::tests::snapshot;
    use observation::{Event, Product, pairing::Agent};
    use std::time::UNIX_EPOCH;

    fn panel(stale: bool, projects: Option<&Projects>, earlier: Option<Access>) -> (Item, Link) {
        panel_for(stale, projects, earlier, Access::LookOnly)
    }

    fn panel_for(
        stale: bool,
        projects: Option<&Projects>,
        earlier: Option<Access>,
        access: Access,
    ) -> (Item, Link) {
        let mut observation = Observation::new(Product::Macus, "Sample");
        let generation = observation.begin();
        assert!(observation.apply(&generation, Event::Authenticated(snapshot("Host"))));
        if stale {
            assert!(observation.apply(&generation, Event::Offline));
        }
        let facts = Facts {
            observation,
            agents: vec![],
            instances: None,
            settings: false,
            found: vec![],
        };
        let standing = Standing::HasAccess {
            access,
            expires: UNIX_EPOCH,
            earlier,
        };
        facts
            .agent(Agent::Codex, standing, "Host", Words { projects })
            .unwrap()
    }

    #[test]
    fn can_ask_without_a_project_is_a_working_connection_only() {
        for stale in [false, true] {
            let (item, link) =
                panel_for(stale, Some(&Projects::Known(vec![])), None, Access::Changes);
            assert_eq!(
                link.line,
                if stale {
                    Line::LastKnown
                } else {
                    Line::Allowed
                }
            );
            assert_eq!(item.old, stale);
            assert!(!item.dashed);
            assert!(link.spoken.contains("Can ask. No projects yet."));
            assert!(!link.spoken.contains("has access"));
            assert!(!item.detail.contains("Can look"));
        }
        for projects in [
            Projects::Unavailable,
            Projects::Withdrawing,
            Projects::AgreementNeeded,
            Projects::Known(vec![ProjectAccess::Waiting("shop".into())]),
        ] {
            let (_, link) = panel_for(false, Some(&projects), None, Access::Changes);
            assert_eq!(link.line, Line::NotWorking);
        }
    }

    #[test]
    fn a_missing_confirmation_never_becomes_last_known_access() {
        for (projects, title, reason) in [
            (
                Projects::Unavailable,
                "Access unknown",
                "exOS didn’t answer.",
            ),
            (
                Projects::Withdrawing,
                "Ending access",
                "hasn’t confirmed the end",
            ),
            (
                Projects::AgreementNeeded,
                "Agreement needed",
                "until you allow changes again",
            ),
            (
                Projects::Known(vec![]),
                "No projects yet",
                "No projects yet.",
            ),
            (
                Projects::Known(vec![ProjectAccess::Waiting("shop".into())]),
                "Not confirmed",
                "Access isn’t confirmed for shop.",
            ),
        ] {
            for stale in [false, true] {
                let (item, link) = panel(stale, Some(&projects), None);
                assert_eq!(item.old, stale);
                let expected = if stale {
                    Line::LastKnown
                } else {
                    Line::NotWorking
                };
                assert_eq!(link.line, expected);
                assert!(item.line.contains(title), "{}", item.line);
                assert!(link.spoken.contains(reason), "{}", link.spoken);
                assert_eq!(link.spoken.contains("Last known"), stale);
                assert!(!link.spoken.contains("have access"));
                assert!(!link.spoken.contains("Access ends"));

                let (both, _) = panel(stale, Some(&projects), Some(Access::Changes));
                assert_eq!(both.line, item.line);
                assert!(both.detail.contains("An earlier token still works."));
            }
        }
        let (_, direct) = panel(true, None, None);
        assert_eq!(
            direct.spoken,
            "Codex was last known to have access to Host."
        );
    }

    #[test]
    fn only_the_current_token_has_a_known_expiry() {
        let projects = Projects::Known(vec![ProjectAccess::Look("shop".into())]);
        for stale in [false, true] {
            for earlier in [Access::Changes, Access::LookOnly] {
                let (item, link) = panel(stale, Some(&projects), Some(earlier));
                assert!(link.spoken.contains("Can look in shop."));
                assert!(item.detail.contains("An earlier token still works."));
                assert!(
                    item.detail.contains("The current token ends "),
                    "{}",
                    item.detail
                );
                assert_eq!(link.spoken.contains("Last known"), stale);
            }
        }
    }
}
