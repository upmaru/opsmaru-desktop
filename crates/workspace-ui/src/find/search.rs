//! What Find can lead to, and which of it fits the text. It has only the names
//! that the app has already. It sends nothing and reads nothing.
use crate::{access::agent_name, icons, instances, page::Facts, place::Place, sidebar::this_mac};
use gpui_kit::assets::IconName;
use observation::{
    CREATION_PROJECT, INSTANCE_LIMIT, InstanceRows, InstanceState, Instances, Page,
    pairing::{Access, Agent, Standing},
    visible,
};
use std::{collections::BTreeSet, sync::Arc};

/// As many results as are shown.
pub(super) const SHOWN: usize = 50;
/// The longest text, in characters.
pub(super) const LONGEST: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Go(Place),
    Agent(Agent),
    ConnectAgent,
    Settings,
    ThisMac,
}

impl Target {
    /// The same item, also after its state changed.
    pub(super) fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Go(Place::Instance(one)), Self::Go(Place::Instance(two)))
            | (Self::Go(Place::Details(one)), Self::Go(Place::Details(two))) => {
                one.key() == two.key()
            }
            _ => self == other,
        }
    }

    /// Its own among all results, also after its state changed.
    pub(super) fn id(&self) -> String {
        match self {
            Self::Go(Place::Instance(instance)) => format!("find {:?}", instance.key()),
            Self::Go(Place::Details(instance)) => format!("find details {:?}", instance.key()),
            _ => format!("find {self:?}"),
        }
    }

    /// Something to do, and not a place to go to.
    pub(super) fn is_command(&self) -> bool {
        matches!(
            self,
            Self::Go(Place::NewInstance) | Self::ConnectAgent | Self::Settings | Self::ThisMac
        )
    }

    pub(super) fn icon(&self) -> IconName {
        match self {
            Self::Go(Place::Now) => icons::NOW,
            Self::Go(Place::Map) => icons::MAP,
            Self::Go(Place::History) => icons::HISTORY,
            Self::Go(Place::Project(_)) => icons::PROJECT,
            Self::Go(Place::Details(_) | Place::Instance(_)) => icons::INSTANCE,
            Self::Go(Place::NewInstance) => icons::ADD,
            Self::Agent(_) | Self::ConnectAgent => icons::AGENT,
            Self::Settings => icons::SETTINGS,
            Self::ThisMac => icons::THIS_MAC,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Item {
    pub(super) target: Target,
    pub(super) name: String,
    /// Goes on after the name, such as "in shop, Running".
    pub(super) detail: String,
    /// It is as last known.
    pub(super) old: bool,
}

impl Item {
    fn new(target: Target, name: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            target,
            name: name.into(),
            detail: detail.into(),
            old: false,
        }
    }

    pub(super) fn spoken(&self) -> String {
        format!("{} {}", self.name, self.detail).trim_end().into()
    }
}

/// What the text is compared with, in small letters.
struct Words {
    name: String,
    /// Such as the project of an instance.
    also: String,
}

/// How well a name fits, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Whole,
    Beginning,
    Inside,
    /// Each word is in the name or in what belongs to it.
    Apart,
}

impl Words {
    fn new(name: &str, also: &str) -> Self {
        Self {
            name: name.to_lowercase(),
            also: also.to_lowercase(),
        }
    }

    fn fit(&self, text: &str) -> Option<Fit> {
        let has = |word: &str| self.name.contains(word) || self.also.contains(word);
        Some(match () {
            _ if self.name == text => Fit::Whole,
            _ if self.name.starts_with(text) => Fit::Beginning,
            _ if self.name.contains(text) => Fit::Inside,
            _ if text.split_whitespace().all(has) => Fit::Apart,
            _ => return None,
        })
    }
}

/// Everything there is to find.
#[derive(Default)]
pub(super) struct Index {
    /// All but the instances.
    few: Vec<(Item, Words)>,
    list: Option<Instances>,
    /// Of each row of the list.
    rows: Vec<Words>,
}

#[derive(Debug, Default)]
pub(super) struct Results {
    /// The places first and then the commands, or the other way around if a
    /// command fits better.
    pub(super) items: Vec<Item>,
    /// How many fit, also those that are not shown.
    pub(super) total: usize,
}

impl Results {
    pub(super) fn position(&self, target: &Target) -> Option<usize> {
        self.items.iter().position(|item| item.target.is(target))
    }
}

/// The rows are the ones last sent, or last known.
fn listed(list: &Instances) -> bool {
    matches!(
        list.state,
        InstanceState::Current | InstanceState::NotCurrent(_)
    )
}

impl Index {
    pub(super) fn new(facts: &Facts) -> Self {
        let mut few = Vec::new();
        let mut add = |target, name: &str, detail: &str, also| {
            few.push((Item::new(target, name, detail), Words::new(name, also)));
        };
        for (page, place, name) in [
            (Page::Now, Place::Now, "Now"),
            (Page::Map, Place::Map, "Map"),
            (Page::History, Place::History, "History"),
        ] {
            if facts.pages.contains(&page) {
                add(Target::Go(place), name, "page", "");
            }
        }
        let can = facts.can;
        if can.create {
            let detail = format!("in {CREATION_PROJECT}");
            add(
                Target::Go(Place::NewInstance),
                "Create instance",
                &detail,
                "",
            );
        }
        if can.connect_agent {
            add(Target::ConnectAgent, "Connect an agent", "", "");
        }
        if can.settings {
            add(Target::Settings, "Settings", "", "");
            add(Target::ThisMac, this_mac(), "in Settings", "Settings");
        }
        let offered = facts.pages.contains(&Page::Instances);
        let list = facts.instances.as_ref();
        let list = list.filter(|list| offered && listed(list)).cloned();
        if let Some(list) = &list {
            for name in projects(&list.rows) {
                let shown = visible(&name);
                add(Target::Go(Place::Project(name)), &shown, "project", "");
            }
        }
        if can.connect_agent {
            for (agent, standing) in &facts.agents {
                let detail = match standing {
                    Standing::HasAccess {
                        access: Access::LookOnly,
                        ..
                    } => "agent, can only look",
                    Standing::HasAccess { .. } => "agent, can make changes",
                    _ => continue,
                };
                add(Target::Agent(*agent), agent_name(*agent), detail, "");
            }
        }
        let rows = list.iter().flat_map(|list| list.rows.iter());
        let rows = rows.map(|row| Words::new(&visible(&row.name), &visible(&row.project)));
        Self {
            rows: rows.collect(),
            few,
            list,
        }
    }

    /// Whether these facts would give the same.
    pub(super) fn same(one: &Facts, two: &Facts) -> bool {
        let lists = match (&one.instances, &two.instances) {
            (None, None) => true,
            (Some(one), Some(two)) => {
                Arc::ptr_eq(&one.rows, &two.rows)
                    && one.state == two.state
                    && one.more == two.more
                    && one.making == two.making
            }
            _ => false,
        };
        lists && one.pages == two.pages && one.can == two.can && one.agents == two.agents
    }

    fn instance(&self, row: usize) -> Option<Item> {
        let list = self.list.as_ref()?;
        let row = list.rows.get(row)?;
        let old = list.state != InstanceState::Current;
        let state = match list.is_making(row) {
            true => "Creating".into(),
            false => instances::cell(row, 3),
        };
        let known = if old { "last known: " } else { "" };
        let detail = format!("in {}, {known}{state}", visible(&row.project));
        Some(Item {
            old,
            ..Item::new(
                Target::Go(Place::Instance(row.clone())),
                visible(&row.name),
                detail,
            )
        })
    }

    /// The results for this text. Without any, that is all but the instances.
    /// `chosen` is among those shown for as long as it fits.
    pub(super) fn search(&self, text: &str, chosen: Option<&Target>) -> Results {
        let text = text.trim().to_lowercase();
        // The few come first where two fit equally well, so that a long list
        // never hides a page or a command.
        let few = self.few.iter().map(|(_, words)| words);
        let rows = self.rows.iter().filter(|_| !text.is_empty());
        let mut found: Vec<(Fit, usize)> = few
            .chain(rows)
            .enumerate()
            .filter_map(|(at, words)| Some((words.fit(&text)?, at)))
            .collect();
        found.sort_unstable();
        let total = found.len();
        if let Some(chosen) = chosen
            && let Some(at) = self.at(chosen)
            && let Some(rank) = found.iter().position(|(_, found)| *found == at)
            && rank >= SHOWN
        {
            found.swap(SHOWN - 1, rank);
        }
        found.truncate(SHOWN);
        let items = found.into_iter().filter_map(|(fit, at)| {
            let item = match self.few.get(at) {
                Some((item, _)) => item.clone(),
                None => self.instance(at - self.few.len())?,
            };
            Some((fit, item))
        });
        let (commands, places): (Vec<_>, Vec<_>) =
            items.partition(|(_, item)| item.target.is_command());
        let best = |items: &[(Fit, Item)]| items.first().map(|(fit, _)| *fit);
        let first = match (best(&commands), best(&places)) {
            (Some(command), Some(place)) => command < place,
            _ => false,
        };
        let (one, two) = match first {
            true => (commands, places),
            false => (places, commands),
        };
        let items = one.into_iter().chain(two).map(|(_, item)| item).collect();
        Results { items, total }
    }

    /// Where it is among the few and then the rows.
    fn at(&self, target: &Target) -> Option<usize> {
        let Target::Go(Place::Instance(instance)) = target else {
            return self.few.iter().position(|(item, _)| item.target == *target);
        };
        let rows = &self.list.as_ref()?.rows;
        let row = rows.iter().position(|row| row.key() == instance.key())?;
        Some(self.few.len() + row)
    }
}

/// As in the sidebar. `default` always exists.
fn projects(rows: &InstanceRows) -> Vec<String> {
    let names = rows.iter().map(|row| row.project.as_str());
    let names: BTreeSet<_> = names.chain([CREATION_PROJECT]).collect();
    let mut names: Vec<_> = names.into_iter().map(str::to_owned).collect();
    instances::sort_projects(&mut names);
    names
}

/// What the owner has to know about the instances here.
pub(super) fn note(facts: &Facts) -> Option<String> {
    if !facts.pages.contains(&Page::Instances) {
        return None;
    }
    let Some(list) = &facts.instances else {
        return Some("Instances cannot be searched until Macus answers.".into());
    };
    Some(match list.state {
        InstanceState::NotConnected | InstanceState::Failed(_) | InstanceState::Removed => {
            "Instances cannot be searched yet. This app is not connected to workloads.".into()
        }
        InstanceState::Connecting | InstanceState::Waiting => {
            "Instances cannot be searched yet. The app waits for the list.".into()
        }
        InstanceState::NotCurrent(why) => {
            let reason = crate::access::reason(why);
            match list.rows.is_empty() {
                true => format!("Instances cannot be searched. {reason}"),
                false => format!("Instances are as last known. {reason}"),
            }
        }
        InstanceState::Current if list.more => {
            format!("Only the first {INSTANCE_LIMIT} instances can be searched.")
        }
        InstanceState::Current => return None,
    })
}
